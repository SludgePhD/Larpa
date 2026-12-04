---
name: size-overhead
description: Measure the binary size overhead
---

Run the following command to measure the binary size overhead:

```bash
SIZEBENCH=1 cargo test --test sizebench -q 2> /dev/null
```

This will output a Markdown table with the overhead measurement data.

Note that this will build the test binary in `release` mode, but with LTO disabled, to save
iteration time and get a more representative measurement (of the typical non-LTO build profile).
