# The UV view on a Mesh Stack's result (#3190)

- **MSU-Q01 (open).** Does a lasso in the UV view select on the mesh that view
  draws, with the mesh or a lower step picked, and do Shift and Ctrl add and
  remove? Until it's measured the lasso selects nothing there and the status
  line says so (`uv_view.rs`, 2027-01-01). On the Base Mesh it works as before.
- **MSU-Q02 (open).** UV commands other than Move and Flip U were not checked
  on a stack's result. Select UV Border, Select Error UVs and Select Unmapped
  still read the Base Mesh there, as before. Move doesn't turn on there
  (MSU-30); the other UV tools still open, and their edits are refused.
