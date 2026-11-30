# ui — the product: rendering, text, layout, widgets, the compositor and the shell

This is the layer where Soliton owns the most and reuses the most. The foundations are
dependencies — Vello, Parley, Taffy, AccessKit, `winit`, `wgpu`, smithay (ADR-012). The
retained widget engine, the command stream, the compositor and the shell are ours.

| Crate       | Owns                                                                            | Runs on a Linux host |
|-------------|---------------------------------------------------------------------------------|----------------------|
| `render`    | the command-stream trait and its back ends (`vello_cpu`, Vello on `wgpu`), the glyph atlas, damage | yes |
| `text`      | shaping and layout through Parley, font fallback, caches, input-method state     | yes |
| `layout`    | Taffy (flexbox and grid) with incremental relayout                               | yes |
| `widgets`   | the retained widget engine and the standard widget set                           | yes |
| `app`       | the application runtime: window and event loop, theming, localisation, accessibility wiring | yes, through a host back end |
| `compositor`| the graphics service: the Wayland wire, the scene graph, damage, the frame clock, the colour pipeline | library yes, service no |
| `shell`     | panel, dock, launcher, notifications, lock screen — assembled from switchable modules | no |

Rule: `render`, `text`, `layout`, `widgets` and `app` contain nothing that runs only on
Soliton — they build and test on Linux (principle P4 in `docs/plan/16-principles-and-requirements.md`).
The Soliton-specific halves sit behind `target_os` in `app`, and in the `compositor` service.
