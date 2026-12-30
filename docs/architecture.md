# Architecture

[Core](../crates/mix66-core/src/lib.rs) defines the backend contract and
the device snapshot. The [Linux backend](../crates/mix66-core/src/linux.rs)
matches USB model 1235:8203 and opens a read-only ALSA control handle.
It checks the meter count, type and range before reading 30 integers.
Destination order is four analogue outputs, two digital outputs, 18 mixer
slots and six USB capture channels. Input levels use the first matching route.

The [egui application](../crates/mix66-gui/src/main.rs) keeps the handle
on a worker thread. It samples meters about every 40 ms and refreshes
routing every 500 ms. The UI reads the latest snapshot through a mutex.
A failed read drops the handle and triggers another connection attempt
after two seconds.
