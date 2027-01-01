# The UV view on a Mesh Stack's result (#3190)

- **MSU-Q01 (partly answered 2027-01-01, MSU-24..26).** A box (Rectangle)
  over polygons selects on the mesh the UV view draws. Still open there: the
  Freeform, Circle and Ellipse styles, and edges and points. Until they are
  measured they select nothing on a stack's result and the status line says so
  (`uv_view.rs`). On the Base Mesh every lasso works as before. Also open:
  whether a plain drag replaces an older selection; ours does, as elsewhere.
- **MSU-Q02 (open).** UV commands other than Move and Flip U were not checked
  on a stack's result. Select UV Border, Select Error UVs and Select Unmapped
  still read the Base Mesh there, as before. Move doesn't turn on there
  (MSU-30); the other UV tools still open, and their edits are refused.
