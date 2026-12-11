<!-- help-ids: Channels ; template: panel ; since: 0.1.2 -->
# Channels

The **Channels** panel lists every channel of the selected items, one row
per channel: their position, rotation and scale, their other settings and
their user channels. It is where you find a channel to key, link or drag
into the Schematic. It sits beside **Properties** in the Model and Animate
layouts; add it anywhere with **+** > **Data Lists** > **Channels**, or open
it as a floating palette from **Layout** > **Palettes**.

## Parts

| Part | What it does |
|---|---|
| **Lock** | While on, the list keeps the items it shows when you select others. |
| **Load** | While locked, adds the selected items to the list. |
| **Anim** | Shows only animated channels. |
| **Xfrm** | Shows or hides position, rotation and scale. |
| **Item** | Shows or hides every channel that isn't position, rotation or scale. |
| **Options** | **Group by Item** or **Flat List**, and **Show Merged**: one row per channel for all the listed items. |
| **F** | Search the list by channel name. |
| Item rows | One per item, in bold. Its **Position**, **Rotation** and **Scale** sit in their own rows under it, then its other channels, user channels last. |
| **Value** | The channel's value now. Click it to type a new one. |
| **S** | The channel's status: grey ring at rest, red when keyed. Click it to set a key here. |
| **Source** | Where the value comes from: **keys**, **edit** (changed, not keyed yet), **link**, or the render pass that holds it. |

## Common tasks

- **Select a channel**: click its name. **Shift**-click selects a range;
  **Control**-click (**Cmd**-click on a Mac) adds or removes one. Click an
  item's or a Position row's name to select all its channels.
- **Key a channel**: click its light in the **S** column. Clicking a red
  light again leaves the key where it is.
- **Change a value**: click the value and type. **Enter** keeps it, **Esc**
  cancels. On/off channels read **True** or **False** and flip with one
  click. Choices and item links show a small arrow; click to open the list
  (long lists have a filter). Text channels take typed text. Numbers stay
  inside the channel's minimum and maximum. One **Undo** takes it back.
- **Greyed rows**: a channel that is locked or driven by a link, and
  dividers, show greyed and can't be edited here.
- **Edit several items at once**: select them, turn on **Options** >
  **Show Merged**, and change the row. Values that differ show
  **(mixed)**.
- **Drag channels into the Schematic**: press on a channel's name and drag
  it onto the **Schematic**. It appears there as a port on its item. If the
  row is selected, every selected channel comes along; otherwise only that
  row. Press on the name, not on the value or the light, and drag a few
  pixels before it picks up (a plain click still selects).
- **Add channels to a channel set or pass group**: drag the name onto a
  pass group's rows in the **Groups** panel. The group's row is outlined
  while you hover; let go to add the channels.
- **Keep a list while you select other things**: turn on **Lock**.
