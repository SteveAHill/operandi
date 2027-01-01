<!-- help-ids: Select Polygons by Spacing..., Select Vertices by Spacing..., Select Polygon Islands by Spacing..., operandi.select.polygonsBySpacing, operandi.select.verticesBySpacing, operandi.select.polygonIslandsBySpacing, Grow with Pattern..., operandi.select.growPattern, Edges by Length..., Edges by Normal..., Edges by Direction..., Polygons by Area..., Random Selection..., Select Non-Adjacent Polygons..., Select Non-Adjacent Vertices..., Edges by Polygon Angle..., Colinear by Angle..., operandi.select.edgeLength, operandi.select.edgeNormal, operandi.select.edgeDirection, operandi.select.polygonArea, operandi.select.random, operandi.select.nonAdjacent, operandi.select.nonAdjacentVertices, operandi.select.edgePolygonAngle, operandi.select.vertexColinearAngle ; template: concept ; since: 0.1.0 -->
# Conditional selection

These commands select the elements that meet a measured condition: a length, a direction, an area, a chance, or an angle. They are in the Select > Conditional menu. Each opens a dialog with its settings first.

## Commands

| Button | Selects | Settings (defaults) |
|---|---|---|
| **Edges by Length...** | Edges shorter than, between or longer than a length. | **Operator** Range, **Length** 0.1 m, **Minimum** 0 m, **Maximum** 1 m |
| **Edges by Normal...** | Edges that face like the last selected edge. | **Tolerance** 0°; **Open Edges** Outward (a border edge faces out of its polygon) or Polygon Normal |
| **Edges by Direction...** | Edges that run like the last selected edge, either way along it. | **Tolerance** 0° |
| **Edges by Polygon Angle...** | Edges whose two polygons meet at an angle in range. | **Convex** on, **Concave** off; **Operator** Greater Than, **Angle** 30° |
| **Polygons by Area...** | Polygons smaller than, between or larger than an area. | **Operator** Range, **Area** 0.01, **Minimum** 0, **Maximum** 1 |
| **Colinear by Angle...** | Points where their two edges bend by at most **Angle**; curve points count too. | **Angle** 1° |
| **Random Selection...** | About **Percentage** of the current mode's elements, drawn from **Seed**. | **Seed** 0, **Percentage** 50% |

The dialogs in the table also have **Deselect**, which takes the matching elements out of the selection instead of adding them. Edges by Normal and Edges by Direction compare with the last edge you selected, so select one edge first.

The commands in the table measure lengths, areas and directions in world space, so a scaled mesh is measured as you see it.

## Select Non-Adjacent Polygons

In **Select > Conditional**, choose **Non-Adjacent Polygons...** to replace the active mesh's polygon selection. Turn on **Deselect** to remove the matching polygons from the current selection instead. **Number** requests a count. When it is 0, **Percentage** requests a share of the mesh's polygons instead. Percentage starts at 10% and is unavailable while Number is nonzero.

By default, selected polygons share no points or edges. Turn on **Allow Shared Vertex** to let them touch at points while still excluding shared edges. **Seed** controls the random order and makes the result repeatable on the same mesh. With the same mesh and seed, increasing Number or Percentage keeps the earlier picks and adds more in the same order. The selection may stop short of the requested size when no more polygons fit.

## Select Non-Adjacent Vertices

In **Select > Conditional**, choose **Non-Adjacent Vertices...** to replace the active mesh's vertex selection. **Seed** controls the repeatable order. **Number** 0 uses **Percentage**, which defaults to 10%. **Deselect** removes the matching vertices from the current selection.

Selected vertices never share an edge. Increasing the count or percentage keeps earlier picks when the mesh and seed stay the same. Selection stops when no more vertices fit.

## Related

- [Select by shape](select-by-shape.md)
- [Select tab](select-tab.md)

## Select by spacing

In **Select > Conditional**, choose what to space on the active mesh.

| Command | Where Operandi measures from |
|---|---|
| **Polygons by Spacing...** | The average position of each polygon’s corners |
| **Vertices by Spacing...** | Each vertex’s position |
| **Polygon Islands by Spacing...** | The average position of all distinct vertices in each island |

Polygons that share a vertex belong to the same island. Picking an island selects all its polygons, edges or vertices in the current component mode. From item mode, it selects polygons.

Set **Number** to the maximum number of picks, or leave it at 0 to use **Percentage** (10% by default, rounded to the nearest whole element). For islands, these settings count islands. **Seed** controls the repeatable order. The default is 0.

**Minimum Distance** is the shortest allowed straight-line distance between picks. At 0, all candidates are eligible. Increase it to spread the picks out. Operandi skips candidates too close to an earlier pick, so you may get fewer than requested. **Space** starts at **Model**. Choose **World** to include item and parent transforms.

The command replaces the selection. Turn on **Deselect** with the same settings to remove those picks from a selection instead.

For example, `operandi.select.verticesBySpacing number:20 minDistance:0.5 space:world seed:7` selects up to 20 vertices at least half a metre apart in world space.

## Grow with Pattern

Select one or more vertices, edges or polygons, then choose **Select > Conditional > Grow with Pattern...**. The command replaces the selection. **Steps** limits growth from the nearest starting element. Vertices follow edges, edges meet at endpoints and polygons meet at shared vertices.

The starting selection is ring 0. **Pattern** repeats from there. Use `1` or `T` to keep a ring and `0` or `F` to skip it. The defaults of 2 steps, offset 0 and pattern `10` keep the starting selection and ring 2. Set **Offset** to 1 to keep only ring 1. Negative offsets wrap backwards.

To keep rings 0, 2 and 4 from the command line, run `operandi.select.growPattern steps:4 offset:0 pattern:10`.
