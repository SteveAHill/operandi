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
  cancels. One **Undo** takes it back.
- **Edit several items at once**: select them, turn on **Options** >
  **Show Merged**, and change the row. Values that differ show
  **(mixed)**.
- **Keep a list while you select other things**: turn on **Lock**.

## Right-click menu

Right-click a channel's name or its **S** light. The menu acts on every
selected channel when the one you clicked is selected, else on the one you
clicked. An entry that can't apply is greyed, and its hover text says why.

| Entry | What it does |
|---|---|
| **Cut**, **Copy**, **Paste** | Copy keeps the value. Cut copies, then puts the channel back to its default. Paste goes only onto the same kind of channel: an angle onto an angle, never onto a distance. |
| **Graph Editor**, **Channel Links**, **Groups** | Open that panel as a floating palette. |
| **Add to Current Channel Set**, **Add to Current Pass Group** | Add the channels to the current set or pass group. |
| **Lock** / **Unlock** | A locked channel can't have its value changed (typing, Paste, Cut, Remove Value, Remove All, scripts). Keying it still works. |
| **Add Key**, **Remove Key** | Key the channel at the current time, or take that key away. Remove Key is greyed when there is no key here. |
| **Next Key**, **Previous Key**, **First Key**, **Last Key** | Move the current time to a key of the selected channels. |
| **Bake** | Puts a key on every frame of the current range. |
| **Remove Value** | Deletes all keys and leaves the channel at its **first key's** value. |
| **Remove All** | Deletes all keys and puts the channel back to its default. |
| **Select Input Items**, **Select Output Items** | Select the items that drive the channels, or the items they drive. |
| **Add Channel to Schematic** | Shows the channels as ports on the Schematic. |

Clicking a light only adds a key. Taking one away is **Remove Key** here.

With the pointer over the panel, **S** keys the selected channels, **I**
selects their input items and **O** their output items. You can change
these in the Input Map.
