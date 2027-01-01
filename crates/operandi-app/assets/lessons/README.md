# Lessons

What **Lessons** in the Tips window and panel lists
(`src/window_layout/tips_window/lesson*.rs`, UIC-334). One lesson is one file,
`<name>.json`. The build picks new files up by itself, in file name order.

A lesson runs in a practice scene of its own, with every tool setting as
shipped. Nothing in it touches the user's scene or settings.

```json
{
  "title": "Bevel: a raised, tapered top",
  "about": "Bevel",
  "scene": ["Cube Unit"],
  "goal": "Give the cube a raised top that is smaller than its base.",
  "finished": "Done. That's a bevel.",
  "steps": [
    {
      "text": "Switch to Polygons ({key:Polygons}).",
      "why": "Bevel works on polygons, so a click has to pick one.",
      "at": "Polygons",
      "show": ["Polygons"],
      "done": { "mode": "Polygons" }
    }
  ]
}
```

- `about`: the command it teaches. One lesson per command.
- `scene`: the command lines that make the practice scene, in an empty mesh
  with a camera and a light. It starts in Items mode with nothing to undo.
- `goal`, `short`, and `text` with `why` are the three levels: **Goal Only**,
  **Short** and **Detailed**. A `short` line covers its step and the ones before
  it, back to the last that has one. The last step needs one.
- `at`: what to point at. A command's name, or `3D View`.
- `show`: the command lines that carry the step out. **Show Me**, **Skip Step**
  and the check run these. A few small steps show a drag better than one big one.
- `done`: what is true afterwards. Everything in it must hold.
- `hints`: what to say when something is off while this step is the one to do,
  such as a wrong selection. Each has an `if`, written like `done`, and a `say`.
  The first that holds shows. None may hold when the step begins: the check
  says so.
- `{key:Action}` in any text becomes the key the user has for that action.

The commands a drag comes down to: `tool.attr <tool> <setting> <value>`, a few
times over. Holding Shift for a new bevel is `tool.apply` first. The
[command list](../../../../docs/guide/src/reference/commands.md) has them all,
and the Command History shows what each click and drag you make comes down to.

Name commands, never a place on screen or a button's wording. Then a button can
move or be renamed and the lesson still works.

## What `done` can check

| | |
|---|---|
| `mode` | The selection mode: `Vertices`, `Edges`, `Polygons`, `Items` |
| `tool` | The open tool's command, or `none` |
| `selected` | How many points, edges or polygons are selected |
| `selectedOver` | More than this many are selected |
| `facing` | Every selected polygon faces `up`, `down` or `side` |
| `heightOver`, `heightUnder` | The middle of the selected polygons is higher, or lower, than this, in meters |
| `areaUnder` | The selected polygons cover less than this, in square meters |
| `polygonsOver` | The mesh has more polygons than this |
| `falloff` | The falloff that is on, as its button says it (`Linear`, `Radial`), or `none` |
| `meshStack` | Steps the mesh's Mesh Stack has, such as `["Polygon Bevel"]`. Others may be there too |

The player goes by the last step whose `done` holds. So say enough that a step
can't look done too early: "no tool open" alone is true at the start. The check
below catches that. When a lesson needs another kind of check, add it to `Done`
in `lesson.rs`.

## Keeping lessons right

Play every lesson and see what is broken:

```bash
OPERANDI_LESSONS_STRICT=1 scripts/check-fast.sh every_lesson_plays
```

It runs each step's `show` and checks its `done`. A failure names the file, the
step, what isn't so and what Operandi said:

```
assets/lessons/bevel.json: step 3 (Start Bevel ({key:Bevel}).): after its
commands the open tool is none, not Bevel. Operandi said: ...
```

To mend it, change that step's `show`, `done` or words to what Operandi does now,
and run it again.

Without `OPERANDI_LESSONS_STRICT` a broken lesson only warns, so it never holds
up someone else's change. The app plays the same check before a lesson starts,
and leaves a lesson that fails it off the list.

Never name another app.
