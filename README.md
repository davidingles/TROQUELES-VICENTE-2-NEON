# Troqueles Vicente 2.0 · ASTRA

Editor CAD nativo para Windows x64, desarrollado en Rust con egui, wgpu y rstar. Permite dibujar en milímetros, clasificar cortes y hendidos, plegar cajas y comparar distribuciones de paletizado.

## Uso en Windows

Abre **Troqueles-Vicente-ASTRA.exe**. Necesitas un controlador gráfico compatible con wgpu. El catálogo de fábrica y las texturas de cartón están integrados en el ejecutable. Para conservar tus diseños al moverlo a otro equipo, copia también tus proyectos, las carpetas de datos personales que uses (`assets/user-models`, `estampas`, `modelos`) y los archivos de favoritos y recientes. Usa una carpeta con permiso de escritura.

| Acción | Teclas |
| --- | --- |
| Abrir SVG, DXF o proyecto JSON | Ctrl+O |
| Guardar proyecto editable, con diálogo de destino | Ctrl+S |
| Seleccionar, mover, acotar | S, G, M |
| Línea, pluma Bézier, lápiz, texto | L, P, N, A |
| Rectángulo, círculo, triángulo o estrella | C repetidamente |
| Recortar, intersección, extender | T, I, F |
| Espejo, matriz, encuadrar todo | O, R, Q |
| Deshacer y rehacer | Ctrl+Z, Ctrl+Y |

## Proyectos y exportaciones

Guarda en **.tv2.json** para seguir editando. Conserva los trazos, curvas, guías, cotas manuales, textos, rellenos, base y apoyo, cartón, pistas de animación, gráfica y fotografía. Las versiones anteriores pueden leer la geometría. Si vuelves a guardar desde una versión anterior puedes perder los datos nuevos. El historial de deshacer pertenece a la sesión.

El menú del disquete permite exportar SVG y DXF en milímetros, PDF 1:1 o ajustado a A4, OBJ estático, GLB animado con texturas y escenas de Blender. Para generar **.blend** hace falta Blender instalado. La publicación web requiere conexión y credenciales de GitHub.

El botón **Plotter** abre la exportación DXF a escala 1:1. Para enviar el trabajo a la máquina, abre ese archivo en el programa de tu plotter.

Para comprobar un plegado, abre un plano con cortes y hendidos, cambia a **2D + 3D** y pulsa **90°** bajo la vista 3D. La escala completa llega a 180°, por lo que 90° aparece al 50 %. Guarda con **Ctrl+S** si quieres conservar esa posición. Mover el control de previsualización por sí solo no activa el aviso de cambios pendientes.

La importación DXF respeta las unidades compatibles de `$INSUNITS` y asume milímetros cuando no se especifican. Las curvas se muestrean para operaciones con segmentos. Revisa cotas, escala y clasificación antes de fabricar, especialmente al recibir archivos de otro programa.

## Compilación y pruebas

```powershell
cargo test --locked -- --include-ignored
cargo build --release --locked
cargo test --release --locked benchmark_sparse_dielines -- --ignored --nocapture
```

El binario se genera en `target/release/troqueles-vicente-2.exe`. El último comando mide la detección de caras y círculos en un dibujo de 12.000 segmentos.
