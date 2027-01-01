# Pen pressure on brushes

- **PPR-Q1 (open).** Move with the Tablet Nozzle on and its Strength set to
  Pressure: does the strength follow the pen during the drag, or stay as it
  was at the press? If it follows, what happens to points already moved when
  the pressure drops? Until it's measured the press holds for the whole
  stroke (`sculpt.rs` `capture`, 2027-01-01).
- **PPR-Q2 (open).** The same for Emboss.
- **PPR-Q3 (open).** That brushes ignore pressure without the Nozzle comes
  from public documentation, not from a measured stroke. Sculpt
  and paint brushes do so now (PPR-02, PPR-05).
- **PPR-07 (open).** Whether the Vertex Map Tools need the Nozzle too isn't
  known; they still follow the pen without it. So does the smoothing of a
  light Smooth Mode Low Pressure dab (PPR-06, our own choice).
