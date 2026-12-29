# Rostro DRM

El proceso Rust dibuja en la pantalla usando DRM/KMS. Requiere una consola con acceso a la tarjeta y al monitor. Para ver el movimiento con el escritorio abierto, usá [la comparación con voz](comparacion.mp4).

## Demo automática

Ejecutá `rostro demo` o abrí **Rostro Demo** desde el menú de aplicaciones. El avatar sintetiza cuatro frases con voz y gestos en vivo. En el escritorio usa una ventana de mpv. Desde una consola de texto sin sesión gráfica usa DRM. Al terminar se cierra solo. Podés interrumpirlo con Ctrl+C desde la terminal.

## Probar el rostro

En Linux, compilá con `cargo build --release --locked`. Iniciá `./target/release/rostro_drm` en la consola dedicada. Cuando aparezca el mensaje de escucha, usá otra terminal con el mismo entorno de usuario y audio.

```sh
python hablar.py --intencion curiosidad "Hola, ¿cómo estás? Te estaba esperando."
```

También podés ejecutar `python motion_brain.py` e ingresar una frase por línea. Las dos entradas usan el mismo controlador. Si ya hay un controlador activo, enviá los turnos a ese proceso o cerralo antes de iniciar otro.

## Conectar la IA

Mantené abierto `python motion_brain.py --json` y enviá un objeto JSON por línea a su entrada estándar. Leé una respuesta por evento. Cada turno con voz termina cuando finaliza la reproducción. Para manejar el sistema desde Python, importá `MotionBrain` desde el directorio del proyecto y usá el mismo método `handle` dentro de `with MotionBrain() as brain:`.

```jsonl
{"estado":"escuchando"}
{"estado":"pensando","intencion":"duda"}
{"texto":"Hola, ¿cómo estás? Te estaba esperando.","intencion":"curiosidad"}
{"estado":"idle"}
```

Usá `neutral`, `curiosidad`, `duda` o `entusiasmo`. La intención controla los gestos. La voz local conserva su timbre. El campo de texto es obligatorio para hablar. Al terminar se cierra la boca, se sostiene la expresión por cinco segundos y el rostro se desvanece si no llega otra orden. Cerrá la entrada para finalizar el controlador.

## Partes intercambiables

- `motion_brain.py` serializa los turnos y envía la pose a 60 Hz por el socket local privado (ver abajo). El modelo de IA solo entrega texto o estado e intención.
- `voz.py` usa el comando local `ptts` y el modelo español almacenado en caché. Para otro sintetizador, pasá a `MotionBrain(tts=...)` una función que reciba texto, ruta de salida, modelo y voz, y escriba un WAV PCM de 16 bits. Para elegir otro reproductor, pasá `player`, que recibe la ruta y una función para comunicar los labios mientras suena la voz. La reproducción incluida requiere Python con PyGObject, GStreamer 1.0, playbin, wavparse y una salida de audio. La apertura se estima por energía y el ancho por las variaciones entre muestras. Es una aproximación acústica sin reconocimiento de fonemas.
- `gestos.py` combina la expresión, las pausas y los acentos con la postura de la cabeza. Los ángulos se expresan en radianes. Para agregar intenciones editá `INTENTIONS`.
- `src/ipc.rs` recibe las poses. `src/mask.rs` las aplica a los vértices y `src/render.rs` dibuja la malla. El receptor cierra los labios si el emisor deja de enviar cuadros por 250 ms.

## Verificación

```sh
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
ROSTRO_TEST_TTS=1 python -m unittest discover -v
```

La prueba de voz sintetiza español localmente, reproduce con un reloj de audio silencioso y comprueba los mensajes en un socket temporal. Para omitir la síntesis, quitá la variable ROSTRO_TEST_TTS.

## Motor autónomo (experimental)

El renderizador Rust mantiene un motor conductual nativo que puede funcionar
sin ningún cliente ni modelo. El cliente anterior sigue disponible; para no
enviar poses desde Python, usá el cliente semántico nuevo.

```sh
cargo build --release --locked
# Terminal 1: escritorio
./target/release/rostro_drm --ventana
# O consola DRM: ./target/release/rostro_drm
# Terminal 2: cliente opcional
python rostro_client.py "Hola, soy un rostro autónomo."
python rostro_client.py --intencion curiosidad "¿Cómo estás?"
python rostro_client.py --ia
python rostro_client.py --json
```

El cliente semántico no genera cuadros de animación. Solo envía estados,
estímulos emocionales y muestras acústicas. El modelo sigue siendo opcional:
el proceso Rust genera, mezcla y recupera los movimientos. La intención puede
omitirse. El cliente legacy `motion_brain.py` conserva sus modos y expresiones;
su última pose expira después de dos segundos sin actualizaciones.

Socket privado: `$XDG_RUNTIME_DIR/rostro/rostro.sock` o
`$HOME/.cache/rostro/rostro.sock` si XDG_RUNTIME_DIR no existe. El directorio
se crea con modo 0700 y el socket con modo 0600. Para usar un socket en una
ruta propia, definí ROSTRO_SOCKET igual en ambos procesos. El servidor no
elimina automáticamente sockets existentes. Tras una terminación abrupta,
verificá que el proceso anterior ya no exista antes de retirar el socket
obsoleto. Nunca uses una ruta pública para instancias privilegiadas.

### Protocolo local v1

Datagramas UTF-8 JSON, máximo 4096 bytes. No hay una respuesta por datagrama:
el éxito del envío significa que el kernel aceptó el paquete, no que la
aplicación lo procesó. El receptor rechaza versiones y valores inválidos.
Ejemplos:

```jsonl
{"version":1,"type":"state","phase":"listening"}
{"version":1,"type":"stimulus","valence":0.6,"activation":0.4,"dominance":0.1}
{"version":1,"type":"state","phase":"speaking","intention":"curiosidad"}
{"version":1,"type":"audio","opening":0.55,"width":0.3,"onset":0.1}
{"version":1,"type":"state","phase":"resting"}
{"version":1,"type":"reset"}
```

Fases: idle (oculto), resting, listening, thinking, speaking.
Los estímulos admiten valence/dominance [-1,1] y activation [0,1].
Los rasgos acústicos admiten [0,1]. Si se interrumpe el audio, la boca se
cierra y el estado retorna a reposo. El modelo interno tiene recuperación
homeostática; las expresiones no constituyen reconocimiento emocional.

### Apariencia procedural

La geometría clásica permanece por defecto. Para una variante más oscura y
esquelética, con cuencas profundas, pupilas pequeñas, pómulos angulosos y
silueta craneal alargada:

```sh
ROSTRO_STYLE=macabro ROSTRO_PERSONALITY=expresiva ./target/release/rostro_drm --ventana
```

En el estilo macabro, los labios forman una línea recta cuando no hay audio:
la expresión queda en los ojos, cejas y cabeza. Los labios se abren y cierran
con el reloj de reproducción, no con la emoción.

Para escuchar y comprobar sincronización, desde otra terminal del mismo usuario
y con el mismo `ROSTRO_SOCKET`:

```sh
python rostro_client.py --demo-voz
python rostro_client.py --tts espeak-ng "Hola, estoy probando mi voz"
python rostro_client.py --wav /ruta/voz.wav
```

El modo `--tts auto` prefiere ptts si el modelo local está disponible; en caso
contrario usa eSpeak si está instalado. En Arch Linux, las dependencias del
reproductor y la voz de respaldo pueden instalarse con:

```sh
sudo pacman -S --needed espeak-ng python-gobject gstreamer gst-plugins-base gst-plugins-good
```

En DRM directo omití `--ventana`. Los dos estilos usan el mismo motor de
comportamiento; la variante es procedural, no carga un GLB ni texturas.

### Motor expresivo autónomo (segunda iteración)

El motor nativo distingue la intención de sus nueve canales expresivos:
sonrisa, comisuras descendentes, cejas, párpados, tensión, pitch, roll,
mirada vertical y quietud. Los perfiles se interpolan y se recuperan a
velocidades diferentes. Un estado afectivo de recuperación lenta conserva
parte de las emociones anteriores durante la ejecución. No interpreta estados
mentales humanos ni almacena conversaciones.

- Las fases de conversación conservan el afecto al pasar del pensamiento al
  habla o al silencio; los labios siguen exclusivamente las muestras acústicas.
- Las fijaciones de mirada tienen duración y variación acotadas; la cabeza
  sigue a los ojos con una respuesta más lenta.
- Los parpadeos y la movilidad cambian con la activación y la quietud.
  Los acentos acústicos producen pequeños movimientos con un límite de frecuencia.
- El perfil de personalidad se selecciona al iniciar Rust:
  `ROSTRO_PERSONALITY=natural` (predeterminado), `calma` o `expresiva`.
  La configuración permanece durante reset; el afecto no persiste al reiniciar.
- Se reutiliza el búfer de proyección de la malla. No se añaden dependencias ni
  se ejecuta otro modelo neuronal.

Prueba visual desde una segunda sesión SSH, con el rostro ya ejecutándose
y el mismo usuario y socket:

```sh
python rostro_client.py --demo-emociones
```

Recorre las siete emociones sin sintetizar voz, sin IA y sin transmitir poses.
Para probar una intención con voz sigue disponible `--intencion`.

### Pruebas y límites

```sh
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
python -m unittest -v test_contexto test_native
# En Linux con sockets Unix permitidos:
python -m unittest -v test_avatar.AvatarTest.test_single_writer_and_cleanup test_avatar.AvatarTest.test_same_voice_different_gestures
# Smoke test sin pantalla, 120 cuadros:
./target/release/rostro_drm --headless 120
```

Esta iteración no implementa todavía streaming TTS, visemas, percepción
por cámara, persistencia de afecto entre reinicios, un backend Wayland nativo ni page flips KMS.
El render y el análisis acústico originales siguen disponibles. La compilación
Rust y la validación con hardware deben completarse en el equipo objetivo.
