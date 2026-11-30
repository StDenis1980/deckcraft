# Tinta Presenta — Preview 4

> **Status:** 2026-11-17 · draft for the Preview 4 release (10 December 2026), version 0.19.0, with
> the 16 November upstream sync · **Revision history:** 2026-11-16 created (changes from Preview 3,
> 12 November, to #36); 2026-11-17 added the Tinta Office look (#38); 2026-11-25 the Tinta templates (#40, Spanish and Ukrainian text #43). Updated at each weekly sync until the freeze on 7 December; 2026-11-30 added the What's new window, Share Tinta Office and the fixes from testing the freeze build.

Release notes for the GitHub release and the site, in Spanish, Ukrainian and English. Changes since
Preview 3 (v0.15.0, 12 November 2026). Before publishing: build the Windows installers with
`packaging/windows/tinta-build-release.ps1` (in pdfcraft) and run the smoke test on them.

## Español

**Tinta Presenta — vista previa 4.** Versión de prueba: úsela con copias de sus presentaciones.

Novedades:

- **Imágenes SVG:** los iconos y dibujos SVG de PowerPoint se ven y se conservan al guardar, y puede
  insertar archivos .svg.
- **Vídeo y audio:** las opciones de reproducción (volumen, repetir, pantalla completa, inicio
  automático…) se conservan al guardar en .pptx. Un vídeo que esta versión no puede reproducir
  (H.264, HEVC…) se puede convertir a WebM con su propio FFmpeg, sin salir de la presentación.
- **Más fiel a PowerPoint:** el texto de SmartArt y las leyendas de los gráficos se conservan; copiar, duplicar y desagrupar formas dentro
  de grupos funciona como en PowerPoint.
- **Asistentes y automatización:** cada comando indica qué puede hacer, y una sesión puede limitarse
  a ciertos comandos.
- **Plantillas de Tinta:** cuatro presentaciones de inicio con azulejos (charla, informe, propuesta
  para un cliente y taller), con temas propios de Tinta, en Archivo ▸ Nuevo; el texto sale en español si la interfaz está en español.
- **Aspecto de Tinta Office:** los colores y la forma de los controles de Tinta Correo (gris suave
  con un toque ocre, esquinas más redondas), en claro y oscuro; un botón en la pestaña Vista vuelve al aspecto clásico.
- Del proyecto original (DeckCraft): muchas correcciones de gráficos, imágenes y revisión ortográfica.
- **Novedades:** una ventana con lo nuevo de esta versión se abre la primera vez que inicia el programa, y
  después cuando quiera desde Novedades.
- **Compartir Tinta Office:** copia el enlace del sitio web para enviarlo a quien quiera probarla.
- **Nombre de archivo en Guardar como:** se escribe en Archivo › Guardar como, junto al tipo, como en PowerPoint.

Limitaciones conocidas: los vídeos H.264 y HEVC no se reproducen dentro de la aplicación (por las
patentes de esos formatos): conviértalos a WebM o ábralos en el reproductor del sistema; la conversión
necesita FFmpeg instalado.

## Українська

**Tinta Presenta — попередня версія 4.** Тестова версія: працюйте з копіями презентацій.

Що нового:

- **Зображення SVG:** SVG-піктограми й малюнки з PowerPoint показуються і зберігаються, а файли .svg
  можна вставляти.
- **Відео й аудіо:** параметри відтворення (гучність, повтор, на весь екран, автозапуск…)
  зберігаються в .pptx. Відео, яке ця версія не відтворює (H.264, HEVC…), можна перетворити на WebM
  власним FFmpeg, не виходячи з презентації.
- **Ближче до PowerPoint:** текст SmartArt і легенди діаграм зберігаються; копіювання, дублювання й розгрупування фігур у
  групах працюють як у PowerPoint.
- **Асистенти й автоматизація:** кожна команда повідомляє, що вона може робити, а сеанс можна
  обмежити певними командами.
- **Шаблони Tinta:** чотири готові презентації з азулежу (виступ, звіт, пропозиція клієнтові й
  майстер-клас) з власними темами Tinta, у «Файл ▸ Створити»; текст українською, якщо інтерфейс українською.
- **Вигляд Tinta Office:** кольори й форма елементів як у Tinta Correo (м'який сірий з вохристим
  відтінком, заокругленіші кути), у світлій і темній темі; кнопка на вкладці «Вигляд» повертає класичний вигляд.
- З основного проєкту (DeckCraft): багато виправлень діаграм, зображень і перевірки правопису.
- **«Що нового»:** вікно з новим у цій версії відкривається під час першого запуску, а далі — коли
  захочете, командою «Що нового».
- **Поділитися Tinta Office:** копіює посилання на сайт, щоб надіслати його тим, хто хоче спробувати.
- **Ім'я файлу в «Зберегти як»:** вводиться на сторінці «Файл › Зберегти як», поруч із типом, як у PowerPoint.

Відомі обмеження: відео H.264 і HEVC не відтворюються в самій програмі (через патенти на ці
формати): перетворіть їх на WebM або відкрийте в системному програвачі; для перетворення потрібен
встановлений FFmpeg.

## English

**Tinta Presenta — Preview 4.** A test version: work on copies of your presentations.

What's new:

- **SVG pictures:** PowerPoint's SVG icons and drawings show and are kept when you save, and you can
  insert .svg files.
- **Video and audio:** playback options (volume, loop, full screen, start automatically…) are kept
  when saving to .pptx. A video this version can't play (H.264, HEVC…) can be converted to WebM with
  your own FFmpeg without leaving the presentation.
- **Closer to PowerPoint:** SmartArt text and chart legends are kept; copying, duplicating and ungrouping shapes inside groups
  works as in PowerPoint.
- **Assistants and automation:** every command says what it may do, and a session can be limited
  to some commands.
- **Tinta templates:** four starter decks with azulejo tiles (talk, report, client proposal and
  workshop) on Tinta's own themes, in File ▸ New; the text is in Spanish or Ukrainian when the interface is.
- **Tinta Office look:** Tinta Correo's colours and control shapes (soft grey with a touch of ochre,
  rounder corners), light and dark; a button on the View tab switches back to the classic look.
- From the original project (DeckCraft): many chart, picture and spelling fixes.
- **What's new:** a window with what is new in this version opens the first time the app starts, and
  any time after from What's new.
- **Share Tinta Office** copies the website's link, to send to anyone who would like to try it.
- **File name on Save As:** type it on File › Save As, beside the type, as in PowerPoint.

Known limits: H.264 and HEVC videos don't play inside the app (those formats are patented): convert
them to WebM or open them in the system's player; conversion needs FFmpeg installed.
