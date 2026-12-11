# `nodes/`: node editor, graph editor and MaterialX UI (app)

The Node View panel (editing a Material Group as nodes), Node Materials
in the Shading tab, MaterialX import and export in the File menu, and the
animation graph editor (curves over time).

## Start here

- `node_edit_ui.rs`: editing a node view.
- `node_material_ui.rs`: Node Materials and the Node View as a docked
  panel.
- `node_graph_canvas.rs`: the read-only Node Material graph on the
  shared node canvas (`node_canvas/`), with its own style preset.
- `node_view_open.rs`: Window > Node View (Cmd+Shift+N).
- `materialx_ui.rs`: File > Import/Export MaterialX.
- `graph_editor.rs`: the graph editor (GE-01..93). It lives here because
  it is a node-style editor, though its data is in core's `anim/`.

## Testing

`node_edit_ui_tests.rs`, `node_graph_canvas_tests.rs` (the graph's
look is a recorded shape list, `node_graph_canvas_shapes.txt`; rerun with
`OPERANDI_RECORD_GRAPH_SHAPES=1` only when the look is meant to change),
`node_material_ui_tests.rs`,
`node_view_*_tests.rs`, `materialx_ui_tests.rs`,
`shader_layer_menu_tests.rs`.

## See also

[NODE_EDITING_PLAN.md](../../../../docs/NODE_EDITING_PLAN.md),
[MATERIALX_GRAPHS.md](../../../../docs/MATERIALX_GRAPHS.md).
