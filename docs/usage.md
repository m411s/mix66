# Using Mix 6i6

Run `cargo run --locked -- --probe` for a one-time check of clock sync, meter
count and analogue output settings. Run `cargo run --locked` for the desktop app.

- **Levels** shows four analogue inputs and four outputs. Output meters are
  upstream of analogue attenuation. A muted output can still show a signal.
- **Mixer** displays active slots and gain settings for each pair from A/B to I/J.
  The meter measures the source. A controller implementing mute or solo by
  lowering gain can leave a slot at minimum.
- **Routing** lists 30 destinations including S/PDIF and USB capture.

“No route” means the input has no mapped meter destination. Silence on a
mapped channel reads −∞ dBFS. If peaks appear intermittent, close other
meter viewers that read the same hardware counters.
