## What's new

- **Pen pressure** now changes a brush's strength only when you turn on the **Tablet Nozzle** (**Texture > Paint Tools**). If you sculpt or paint with a pen and want pressure, turn it on. Without it a light touch works like the mouse, so **Move** follows the pen all the way.

## Build log

- Without the Tablet Nozzle, pen pressure no longer scales the strength of
  sculpt and paint brushes (#3184, PPR-01 to PPR-07, branch
  pen-pressure-sculpt-move; replaces SC-45's and PNT-140's own choice).
  `sculpt.rs` `ignore_pressure` and `strength_dab`, turned on at the press in
  `sculpt_ui.rs`; `painting_brush.rs` `nozzle_dab`. Parametric Ink's
  Pressure, Low Pressure and Pressure Sets Brush Size still read the pen; the
  Vertex Map Tools still follow it. Tests in `sculpt_ui_tests.rs` (from
  `brushes_ignore_pen_pressure_without_the_nozzle` on) and
  `mcp_pointer_tests.rs`. With the Nozzle on, whether Move and Emboss should
  follow the pen during the drag isn't measured
  (docs/questions/pen-pressure.md). Not hand-checked with a real pen.
