# Forja Estelar

Simulador para crear sistemas solares soltando elementos de la tabla periódica en el espacio vacío. Elegís una mezcla de elementos, una cantidad (de un átomo a millones de soles), qué tan dispersa la soltás y cuánto gira, y la gravedad hace el resto: nubes que colapsan en estrellas, discos que forman planetas, lunas, estrellas binarias, gigantes rojas, supernovas y agujeros negros.

**Jugar:** https://hexshire.github.io/forja-estelar/

## Cómo se juega

1. Armá la mezcla en el **pincel**: hacé click en elementos de la tabla periódica, o usá los presets "Tipo Sol", "Tipo Tierra", "Asteroide" y "Cometa".
2. Elegí la **cantidad** (en átomos), la **dispersión** (de un punto a una nube de años luz), el **giro**, la **inclinación del eje** y la **inclinación de la órbita** (para lanzar fuera del plano).
3. Mirá la **vista previa** del pincel: cómo va a ser lo que soltás y qué le va a pasar.
4. **Arrastrá** en el espacio para soltar y lanzar, o arrastrá desde un planeta o una estrella para dejarlo en órbita alrededor de ese cuerpo. La línea muestra la órbita: verde si queda estable, roja si choca y gris si se escapa.
5. Hacé click en un objeto (en el espacio o en la lista) para ver su **ficha**. Desde ahí podés agregarle lunas a un planeta, o a una estrella un planeta en la zona habitable, un cinturón de asteroides o un cometa.

| Control | Qué hace |
|---|---|
| Arrastrar | Soltar y lanzar lo que tenés en el pincel |
| Arrastrar desde un planeta o estrella | Soltar en órbita circular alrededor de ese cuerpo, a la distancia que elijas |
| Click en un cuerpo | Ver su ficha y seguirlo con la cámara |
| W A S D o flechas | Moverte por el mapa |
| Q / E | Girar la cámara |
| Rueda, + / − | Zoom |
| Shift + arrastrar | Girar e inclinar la cámara |
| Click derecho + arrastrar | Arrastrar el mapa |
| Dos dedos (celular) | Zoom y mover el mapa |

## Qué simula

- **Gravedad newtoniana** entre todos los cuerpos, con paso de tiempo adaptativo. Las órbitas demasiado rápidas para verlas pasan a moverse "sobre rieles" con la fórmula exacta de Kepler.
- **Nubes** que colapsan solo si la gravedad le gana a la presión del gas (criterio de Jeans). Si giran, dejan un disco con planetas: rocosos cerca de la estrella y gaseosos más allá de la línea de nieve. Con mucho giro, se parten en una estrella binaria.
- **Qué nace según la masa y la composición:** planetas rocosos, gigantes gaseosos, enanas marrones, estrellas y agujeros negros. Los elementos pesados nunca se encienden como estrella.
- **Composición que cambia:** las estrellas convierten hidrógeno en helio; las gigantes, helio en carbono y oxígeno; las supergigantes llegan hasta el hierro. Lo que expulsan al morir lleva lo que fabricaron.
- **Evolución estelar:** gigante roja que se traga los planetas cercanos, nebulosa planetaria con enana blanca, o supernova que deja una estrella de neutrones o un agujero negro y una nube con hierro, silicio y oro.
- **Evaporación:** un planeta demasiado caliente pierde masa, más rápido cuanto más calor. Los rocosos primero se funden (planetas de lava); los gaseosos pierden primero el hidrógeno y el helio, y pueden quedar como núcleo rocoso.
- **Asteroides y cometas:** los cuerpos chicos de roca son asteroides (con forma irregular); los de hielo y polvo son cometas, que al acercarse a la estrella forman su coma y su cola, y se van gastando en cada pasada.
- **Límite de Roche:** lo que se acerca demasiado a un cuerpo mucho más masivo se rompe en un anillo de escombros.
- **Zona habitable:** dónde un planeta rocoso podría tener agua líquida.
- **Agujeros negros** dibujados trazando cómo la gravedad curva la luz (sombra, disco de acreción y anillo de fotones).

Unidades: distancia en UA, masa en masas solares, tiempo en años. La física es 3D: las órbitas se pueden inclinar, el disco de una nube gira en el plano perpendicular a su eje (como el del Sol, inclinado 7°) y las lunas nuevas giran sobre el ecuador de su planeta.

## Cómo está hecho

| Archivo | Qué es |
|---|---|
| `index.html` | El juego entero: interfaz, evolución de las estrellas y vista 3D con [Three.js](https://threejs.org/). |
| `sim/src/lib.rs` | El motor de física en Rust: gravedad, paso de tiempo y choques en 3D. Se compila a WebAssembly sin dependencias y queda incrustado en `index.html`. |
| `build.sh` | Corre los tests del motor, lo compila y lo incrusta en `index.html`. |

Si el navegador no puede cargar WebAssembly, el juego usa una versión en JavaScript de la misma física. La barra de arriba indica cuál está usando.

### Compilar el motor

Necesitás [Rust](https://rustup.rs/) y el objetivo de WebAssembly:

```bash
rustup target add wasm32-unknown-unknown
```

```bash
./build.sh
```

Para correr solo los tests:

```bash
cargo test --manifest-path sim/Cargo.toml
```

`index.html` se abre directo en el navegador, sin servidor.

## Licencia

[MIT](LICENSE)
