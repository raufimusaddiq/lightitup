# Accessibility

LightItUp draws desktop widgets that AI agents design, so a widget's accessibility depends on the
choices made by its author or agent. The engine's part is to make accessible choices possible
and never to force inaccessible ones.

## What the engine supports

- Per-monitor DPI awareness. Widgets scale correctly on high-DPI and mixed-DPI setups.
- No preset styling. Authors can choose any contrast, text size, or color scheme.
- Static 3D by default (motion arrives in v0.3.0). There is no forced animation or flashing.
- The system tray menu opens the widget showcase, reloads every widget, or exits LightItUp.

## Known limitations

- Widgets are custom-drawn (Direct2D / wgpu). They are not exposed to screen readers through UI
  Automation yet.
- Desktop interaction (dragging and the tray) is mouse-only. Keyboard control is limited to the
  global hotkeys a widget declares.
- The engine does not check widget contrast. Review agent-generated widgets yourself.

## Reporting a barrier

Open an issue that describes the barrier, your setup (Windows version, assistive technology), and the
widget involved. Accessibility issues are treated as bugs.
