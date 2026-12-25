# Rust mistake log

- Build 1: `Mat4::perspective_rh` and `Mat4::look_at_rh` do not exist in glam 0.34 (code written from older glam knowledge). Caught by: compiler.
- step 2, build 1: 5 errors. My edit script stopped halfway (it expected a line rustfmt had since reflowed), leaving renderer.rs half changed; I then built anyway. Caught by: compiler.
