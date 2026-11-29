//! Motor de física de Forja Estelar.
//!
//! Hace la parte que más trabaja con muchos objetos: la gravedad entre todos los pares,
//! el paso de tiempo adaptativo y la detección de choques, en 3D. El resto del juego
//! (evolución de las estrellas, fusiones, dibujo) queda en `index.html`.
//!
//! Se compila a WebAssembly sin dependencias. El juego escribe los cuerpos en memoria
//! compartida, llama a [`step`] y lee las posiciones nuevas y los choques.
//!
//! Unidades: distancia en UA, masa en masas solares, tiempo en años.

use std::f64::consts::PI;

/// Constante de gravitación en UA³ / (M☉ · año²).
const G: f64 = 4.0 * PI * PI;

/// Por debajo de esta masa (~10 Tierras) un cuerpo cuenta como "chico".
const MBIG: f64 = 3e-5;

/// Datos por cuerpo, en este orden.
pub const STRIDE: usize = 10;
const X: usize = 0; // posición x, y, z
const VX: usize = 3; // velocidad x, y, z
const M: usize = 6; // masa
const R: usize = 7; // radio (para los choques)
const CLOUD_R: usize = 8; // radio de nube (0 si es sólido)
const COLLAPSING: usize = 9; // 1 si es una nube que está colapsando

struct Sim {
    bodies: Vec<f64>,
    acc: Vec<f64>,
    hits: Vec<u32>,
    nhits: u32,
}

static mut SIM: Sim = Sim { bodies: Vec::new(), acc: Vec::new(), hits: Vec::new(), nhits: 0 };

// El motor corre en un solo hilo (WebAssembly en el navegador), así que hay una sola simulación.
fn sim() -> &'static mut Sim {
    unsafe { &mut *core::ptr::addr_of_mut!(SIM) }
}

/// Tiempo de caída libre de una nube de radio `r` y masa `m`.
fn tff(r: f64, m: f64) -> f64 {
    (r * r * r / (G * m)).sqrt()
}

/// Dos cuerpos chicos, de masa parecida y a más de 0,05 UA no se atraen entre sí:
/// esa fuerza es despreciable frente a la de su estrella. De cerca sí (planetas dobles, lunas grandes).
fn weak(ma: f64, mb: f64, d2: f64) -> bool {
    d2 > 0.0025 && ma < MBIG && mb < MBIG && ma < 10.0 * mb && mb < 10.0 * ma
}

/// Vector y distancia al cuadrado del cuerpo `a` al `c` (índices ya multiplicados por STRIDE).
fn delta(b: &[f64], a: usize, c: usize) -> ([f64; 3], f64) {
    let d = [b[c + X] - b[a + X], b[c + X + 1] - b[a + X + 1], b[c + X + 2] - b[a + X + 2]];
    (d, d[0] * d[0] + d[1] * d[1] + d[2] * d[2])
}

/// Reserva lugar para `cap` cuerpos y devuelve dónde escribirlos (`cap * STRIDE` números).
/// Después de llamarla hay que volver a crear las vistas de memoria en JavaScript.
#[no_mangle]
pub extern "C" fn buf_ptr(cap: u32) -> *mut f64 {
    let s = sim();
    let c = cap as usize;
    s.bodies.resize(c * STRIDE, 0.0);
    s.acc.resize(c * 3, 0.0);
    s.hits.resize(c * 8, 0);
    s.bodies.as_mut_ptr()
}

/// Pares de índices de cuerpos que se tocaron en el último paso.
#[no_mangle]
pub extern "C" fn hits_ptr() -> *const u32 {
    sim().hits.as_ptr()
}

/// Cantidad de pares en [`hits_ptr`].
#[no_mangle]
pub extern "C" fn hit_count() -> u32 {
    sim().nhits
}

/// Paso de tiempo seguro para los `n` cuerpos actuales: 1/628 de la órbita más rápida,
/// y 1/20 del tiempo de caída de las nubes que colapsan.
#[no_mangle]
pub extern "C" fn max_dt(n: u32) -> f64 {
    let b = &sim().bodies;
    let n = n as usize;
    let mut m = 1e9_f64;
    for i in 0..n {
        let a = i * STRIDE;
        if b[a + COLLAPSING] > 0.0 && b[a + CLOUD_R] > 0.0 {
            m = m.min(0.05 * tff(b[a + CLOUD_R], b[a + M]));
        }
        for j in i + 1..n {
            let c = j * STRIDE;
            let q = delta(b, a, c).1.sqrt().max(b[a + CLOUD_R]).max(b[c + CLOUD_R]);
            if weak(b[a + M], b[c + M], q * q) {
                continue;
            }
            m = m.min(0.01 * (q * q * q / (G * (b[a + M] + b[c + M]))).sqrt());
        }
    }
    m.max(1e-12)
}

/// Avanza `dt` años (Euler simpléctico) y devuelve el paso seguro para el siguiente.
/// Adentro de una nube la gravedad es la de una esfera uniforme, no la de un punto.
/// Anota los choques (nube con nube o sólido con sólido; el gas atraviesa los sólidos).
#[no_mangle]
pub extern "C" fn step(n: u32, dt: f64) -> f64 {
    let s = sim();
    let n = n as usize;
    let (b, acc, hits) = (&mut s.bodies, &mut s.acc, &mut s.hits);
    let max_hits = hits.len() / 2;
    let mut nd = 1e9_f64;
    let mut nh = 0usize;
    acc[..3 * n].fill(0.0);
    for i in 0..n {
        let a = i * STRIDE;
        let (ma, ra, ca) = (b[a + M], b[a + R], b[a + CLOUD_R]);
        if b[a + COLLAPSING] > 0.0 && ca > 0.0 {
            nd = nd.min(0.05 * tff(ca, ma));
        }
        for j in i + 1..n {
            let c = j * STRIDE;
            let (d, d2) = delta(b, a, c);
            let d2 = d2 + 1e-20;
            let touch = ra + b[c + R];
            if d2 < touch * touch && (ca > 0.0) == (b[c + CLOUD_R] > 0.0) && nh < max_hits {
                hits[2 * nh] = i as u32;
                hits[2 * nh + 1] = j as u32;
                nh += 1;
            }
            let mb = b[c + M];
            if weak(ma, mb, d2) {
                continue;
            }
            let q = d2.sqrt().max(ca).max(b[c + CLOUD_R]);
            let q3 = q * q * q;
            let k = G / q3;
            for x in 0..3 {
                acc[3 * i + x] += d[x] * k * mb;
                acc[3 * j + x] -= d[x] * k * ma;
            }
            nd = nd.min(0.01 * (q3 / (G * (ma + mb))).sqrt());
        }
    }
    for i in 0..n {
        let a = i * STRIDE;
        for x in 0..3 {
            b[a + VX + x] += acc[3 * i + x] * dt;
            b[a + X + x] += b[a + VX + x] * dt;
        }
    }
    s.nhits = nh as u32;
    nd.max(1e-12)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(i: usize, pos: [f64; 3], vel: [f64; 3], m: f64, r: f64, cloud: f64) {
        let b = &mut sim().bodies;
        let a = i * STRIDE;
        b[a..a + 3].copy_from_slice(&pos);
        b[a + VX..a + VX + 3].copy_from_slice(&vel);
        b[a + M] = m;
        b[a + R] = r;
        b[a + CLOUD_R] = cloud;
        b[a + COLLAPSING] = if cloud > 0.0 { 1.0 } else { 0.0 };
    }

    /// Simula un año y devuelve la posición del cuerpo 1 relativa al 0.
    fn one_year() -> [f64; 3] {
        let mut t = 0.0;
        let mut dt = max_dt(2);
        while t < 1.0 {
            let d = dt.min(1.0 - t);
            dt = step(2, d);
            t += d;
        }
        let b = &sim().bodies;
        [b[STRIDE] - b[0], b[STRIDE + 1] - b[1], b[STRIDE + 2] - b[2]]
    }

    // Los tests comparten la simulación global, así que todo va en uno solo, en orden.
    #[test]
    fn fisica() {
        buf_ptr(4);
        let v = G.sqrt();

        // Una Tierra en órbita circular a 1 UA de un Sol vuelve al mismo lugar en un año.
        put(0, [0.0; 3], [0.0; 3], 1.0, 0.00465, 0.0);
        put(1, [1.0, 0.0, 0.0], [0.0, v, 0.0], 3e-6, 4.26e-5, 0.0);
        let [x, y, z] = one_year();
        assert!((x - 1.0).abs() < 0.02 && y.abs() < 0.05 && z == 0.0, "terminó en ({x}, {y}, {z})");
        assert!(((x * x + y * y).sqrt() - 1.0).abs() < 0.005, "la órbita dejó de ser circular");
        assert_eq!(hit_count(), 0);

        // La misma órbita, inclinada 90° (en el plano x-z), también se cierra y no se sale de su plano.
        put(0, [0.0; 3], [0.0; 3], 1.0, 0.00465, 0.0);
        put(1, [1.0, 0.0, 0.0], [0.0, 0.0, v], 3e-6, 4.26e-5, 0.0);
        let [x, y, z] = one_year();
        assert!((x - 1.0).abs() < 0.02 && z.abs() < 0.05 && y.abs() < 1e-12, "terminó en ({x}, {y}, {z})");

        // Dos cuerpos que se tocan, uno arriba del otro, quedan anotados como choque.
        put(0, [0.0; 3], [0.0; 3], 1.0, 0.1, 0.0);
        put(1, [0.0, 0.0, 0.15], [0.0; 3], 1e-3, 0.1, 0.0);
        step(2, 1e-6);
        assert_eq!(hit_count(), 1);
        assert_eq!(&sim().hits[..2], &[0, 1]);

        // El gas atraviesa los sólidos: una nube encima de una estrella no cuenta como choque.
        put(1, [0.0; 3], [0.0; 3], 1.0, 50.0, 50.0);
        step(2, 1e-6);
        assert_eq!(hit_count(), 0);

        // Dos planetas chicos y lejanos no se atraen; de cerca, sí.
        assert!(weak(3e-6, 3e-6, 1.0));
        assert!(!weak(3e-6, 3e-6, 1e-6));
        assert!(!weak(3e-6, 3e-8, 1.0), "una luna siente a su planeta");
    }
}
