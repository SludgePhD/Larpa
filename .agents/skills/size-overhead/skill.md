---
id: size-overhead
name: Measure the binary size overhead
---

Use the following bash command to run the included size benchmarks.
The command will output a markdown table listing the binary size overhead.

```bash
SIZEBENCH=1 cargo test --test sizebench -q 2> /dev/null
```
