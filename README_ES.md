# MosaicPlus

**Idiomas:** [English](README.md) · [Português](README_PT.md) · [Español](README_ES.md) · [简体中文](README_ZH.md) · [日本語](README_JA.md) · [Русский](README_RU.md)

> [!WARNING]
> **MosaicPlus está en desarrollo intensivo y actualmente es inestable.** No está listo para producción y pueden producirse pérdida de datos o cambios incompatibles en los proyectos. Úsalo solo con proyectos de prueba y copias de seguridad.

| Estructura de MosaicPlus | Vista previa de MosaicPlus |
| --- | --- |
| ![Dominio de estructura de MosaicPlus](Blueprint/assets/structure_tab.png) | ![Vista previa de MosaicPlus](Blueprint/assets/preview_tab.png) |

MosaicPlus es una aplicación de escritorio offline-first para escribir, organizar y ensamblar libros y otros documentos extensos.

La aplicación usa un lienzo visual para organizar documentos Markdown individuales dentro de un manuscrito mayor. Los documentos pueden colocarse libremente, conectarse para representar relaciones y organizarse en un orden de lectura. Ese orden determina cómo se ensamblan en un manuscrito lineal único, que puede editarse como un todo y exportarse a Markdown o DOCX.

Los proyectos no están restringidos a una jerarquía ni a un tipo de documento predefinidos. Capítulos, escenas, fichas de personajes, notas de investigación, guiones y documentos de construcción de mundos son archivos Markdown independientes que pueden organizarse según las necesidades del proyecto.

## Qué hace

- Permite disponer piezas Markdown en un lienzo y conectarlas con flechas etiquetadas.
- Guarda todo como archivos `.md` y carpetas, de modo que el proyecto sigue siendo legible fuera de la aplicación.
- Usa Git real para versiones, historial, diffs, apertura de estados anteriores y restauración.
- Funciona sin conexión; un remoto de Git es opcional y solo hace falta para copias de seguridad o colaboración.
- Conserva las pestañas y el editor al cambiar entre Estructura, Versiones y Libro.
- Permite establecer el orden de lectura, previsualizar el manuscrito combinado y exportarlo a Markdown o DOCX.

## Los tres dominios

### Estructura

Navega por el árbol de archivos y coloca los documentos de una carpeta en el lienzo. Las piezas pueden moverse, cambiar de tamaño, contraerse, colorearse y conectarse. Los metadatos se guardan en `.mosaicplus/canvases/`, reflejando la estructura de carpetas del proyecto.

### Versiones

Crea versiones manualmente con un mensaje de commit, consulta el grafo y los diffs, filtra el historial, abre un estado anterior en una carpeta separada, restaura una versión y sincroniza con un remoto de Git.

### Libro

Construye el manuscrito a partir de los archivos del proyecto, reordena la secuencia de lectura, previsualiza el documento renderizado y expórtalo a Markdown o DOCX. La configuración del orden se guarda en `.mosaicplus/book.json`.

## Formato del proyecto

Los proyectos son directorios normales:

```text
mi-novela/
├── .mosaicplus/
│   ├── book.json
│   └── canvases/
│       ├── .canvas.json
│       ├── personajes/
│       │   └── .canvas.json
│       └── capítulos/
│           └── .canvas.json
├── personajes/
│   └── ana.md
├── capítulos/
│   ├── capítulo-1.md
│   └── capítulo-2.md
└── .git/
```

- Los archivos Markdown contienen la escritura.
- `.mosaicplus/canvases/` contiene los datos JSON del lienzo.
- `.mosaicplus/book.json` contiene la configuración del orden de lectura.
- Git almacena el historial en su formato estándar.
- `.mosaicplus/` está pensado para conservarse y versionarse junto con el texto.
- Los archivos Markdown y JSON pueden abrirse con cualquier editor o cliente Git.

Guardar y crear versiones son operaciones distintas. El guardado automático escribe el trabajo en disco, mientras que el commit solo se crea al elegir **Crear versión**. Si una edición externa modifica un archivo después de haber sido cargado, MosaicPlus informa de un conflicto en lugar de sobrescribir silenciosamente la copia del disco.

## Instalación y desarrollo

MosaicPlus es una aplicación Tauri creada con React/TypeScript y Rust.

### Requisitos

- Node.js 18 o posterior
- npm
- Rust 1.85 o posterior
- Git
- Los paquetes de plataforma necesarios para Tauri/Wry y libgit2

### Instalar y ejecutar

```bash
npm install
npm run tauri dev
```

El servidor de desarrollo Vite utiliza el puerto `1420`.

### Otros comandos

```bash
npm run dev          # Inicia el servidor frontend
npm run typecheck    # Comprueba los tipos TypeScript
npm run build        # Comprueba tipos y genera el build
npm run preview      # Previsualiza el build
npm run tauri build  # Genera la aplicación de escritorio
```

Comprobaciones del backend:

```bash
cd src-tauri
cargo check
cargo test
cargo clippy --all-targets --all-features
```

Un navegador normal puede mostrar partes de la interfaz, pero las operaciones de proyecto necesitan el shell de Tauri y sus comandos registrados.

## Arquitectura

El frontend usa React 18, TypeScript, Vite, Zustand, CodeMirror 6, Tailwind CSS, Radix UI, dnd-kit e IPC de Tauri. Los componentes de dominio nunca llaman directamente a Tauri; usan hooks o stores.

El backend de Rust mantiene el estado en memoria y usa un worker asíncrono para guardar en disco mediante archivos temporales, fsync y renombrado atómico. Comprueba cambios externos antes de sobrescribir y mantiene ordenadas operaciones como guardar, renombrar y eliminar.

Los metadatos de lienzo usan ahora `.mosaicplus/canvases/`. La raíz del proyecto usa `.mosaicplus/canvases/.canvas.json`, y el formato antiguo `<carpeta>/<carpeta>.json` ya no es compatible.

## Pruebas

Las pruebas de arquitectura, contrato IPC y recorrido extremo a extremo están en `src-tauri/tests/`.

```bash
cd src-tauri
cargo test
```

Desde la raíz del repositorio, para comprobar el frontend:

```bash
npm run typecheck
npm run build
```

## Privacidad y propiedad de los datos

MosaicPlus no tiene su propio servidor de sincronización. Los datos permanecen en archivos locales y pueden respaldarse o compartirse mediante cualquier remoto Git, como GitHub o GitLab.

No existe una base de datos propietaria: los metadatos del lienzo son JSON, la escritura es Markdown y el historial usa Git estándar.

## Licencia

MIT. Consulta `LICENSE` para obtener más detalles.
