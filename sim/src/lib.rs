//! Motor de física de Forja Estelar.
//!
//! Hace la parte que más trabaja con muchos objetos: la gravedad entre todos los pares,
//! el paso de tiempo adaptativo y la detección de choques. El resto del juego (evolución de
//! las estrellas, fusiones, dibujo) queda en `index.html`.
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

/// Datos por cuerpo: x, y, vx, vy, masa, radio, radio de nube (0 si es sólido), colapsando (0 o 1).
pub const STRIDE: usize = 8;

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

/// Reserva lugar para `cap` cuerpos y devuelve dónde escribirlos (`cap * STRIDE` números).
/// Después de llamarla hay que volver a crear las vistas de memoria en JavaScript.
#[no_mangle]
pub extern "C" fn buf_ptr(cap: u32) -> *mut f64 {
    let s = sim();
    let c = cap as usize;
    s.bodies.resize(c * STRIDE, 0.0);
    s.acc.resize(c * 2, 0.0);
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
        if b[a + 7] > 0.0 && b[a + 6] > 0.0 {
            m = m.min(0.05 * tff(b[a + 6], b[a + 4]));
        }
        for j in i + 1..n {
            let c = j * STRIDE;
            let (dx, dy) = (b[c] - b[a], b[c + 1] - b[a + 1]);
            let q = (dx * dx + dy * dy).sqrt().max(b[a + 6]).max(b[c + 6]);
            if weak(b[a + 4], b[c + 4], q * q) {
                continue;
            }
            m = m.min(0.01 * (q * q * q / (G * (b[a + 4] + b[c + 4]))).sqrt());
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
    acc[..2 * n].fill(0.0);
    for i in 0..n {
        let a = i * STRIDE;
        let (xa, ya, ma, ra, ca) = (b[a], b[a + 1], b[a + 4], b[a + 5], b[a + 6]);
        if b[a + 7] > 0.0 && ca > 0.0 {
            nd = nd.min(0.05 * tff(ca, ma));
        }
        for j in i + 1..n {
            let c = j * STRIDE;
            let (dx, dy) = (b[c] - xa, b[c + 1] - ya);
            let d2 = dx * dx + dy * dy + 1e-20;
            let touch = ra + b[c + 5];
            if d2 < touch * touch && (ca > 0.0) == (b[c + 6] > 0.0) && nh < max_hits {
                hits[2 * nh] = i as u32;
                hits[2 * nh + 1] = j as u32;
                nh += 1;
            }
            let mb = b[c + 4];
            if weak(ma, mb, d2) {
                continue;
            }
            let q = d2.sqrt().max(ca).max(b[c + 6]);
            let q3 = q * q * q;
            let k = G / q3;
            acc[2 * i] += dx * k * mb;
            acc[2 * i + 1] += dy * k * mb;
            acc[2 * j] -= dx * k * ma;
            acc[2 * j + 1] -= dy * k * ma;
            nd = nd.min(0.01 * (q3 / (G * (ma + mb))).sqrt());
        }
    }
    for i in 0..n {
        let a = i * STRIDE;
        b[a + 2] += acc[2 * i] * dt;
        b[a + 3] += acc[2 * i + 1] * dt;
        b[a] += b[a + 2] * dt;
        b[a + 1] += b[a + 3] * dt;
    }
    s.nhits = nh as u32;
    nd.max(1e-12)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(i: usize, v: [f64; STRIDE]) {
        let b = &mut sim().bodies;
        b[i * STRIDE..(i + 1) * STRIDE].copy_from_slice(&v);
    }

    // Los tests comparten la simulación global, así que todo va en uno solo, en orden.
    #[test]
    fn fisica() {
        buf_ptr(4);

        // Una Tierra en órbita circular a 1 UA de un Sol vuelve al mismo lugar en un año.
        let v = (G / 1.0_f64).sqrt();
        put(0, [0.0, 0.0, 0.0, 0.0, 1.0, 0.00465, 0.0, 0.0]);
        put(1, [1.0, 0.0, 0.0, v, 3e-6, 4.26e-5, 0.0, 0.0]);
        let mut t = 0.0;
        let mut dt = max_dt(2);
        while t < 1.0 {
            let d = dt.min(1.0 - t);
            dt = step(2, d);
            t += d;
        }
        let b = &sim().bodies;
        let (x, y) = (b[STRIDE] - b[0], b[STRIDE + 1] - b[1]);
        assert!((x - 1.0).abs() < 0.02 && y.abs() < 0.05, "la Tierra terminó en ({x}, {y})");
        assert!(((x * x + y * y).sqrt() - 1.0).abs() < 0.005, "la órbita dejó de ser circular");
        assert_eq!(hit_count(), 0);

        // Dos cuerpos que se tocan quedan anotados como choque.
        put(0, [0.0, 0.0, 0.0, 0.0, 1.0, 0.1, 0.0, 0.0]);
        put(1, [0.15, 0.0, 0.0, 0.0, 1e-3, 0.1, 0.0, 0.0]);
        step(2, 1e-6);
        assert_eq!(hit_count(), 1);
        assert_eq!(&sim().hits[..2], &[0, 1]);

        // El gas atraviesa los sólidos: una nube encima de una estrella no cuenta como choque.
        put(1, [0.0, 0.0, 0.0, 0.0, 1.0, 50.0, 50.0, 1.0]);
        step(2, 1e-6);
        assert_eq!(hit_count(), 0);

        // Dos planetas chicos y lejanos no se atraen; de cerca, sí.
        assert!(weak(3e-6, 3e-6, 1.0));
        assert!(!weak(3e-6, 3e-6, 1e-6));
        assert!(!weak(3e-6, 3e-8, 1.0), "una luna siente a su planeta");
    }
}
