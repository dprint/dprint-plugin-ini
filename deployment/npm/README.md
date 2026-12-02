# @dprint/ini

npm distribution of [dprint-plugin-ini](https://github.com/dprint/dprint-plugin-ini), which formats INI files.

Use this with [@dprint/formatter](https://github.com/dprint/js-formatter) or just use @dprint/formatter and download the [dprint-plugin-ini Wasm file](https://github.com/dprint/dprint-plugin-ini/releases).

## Example

```ts
import { createFromBuffer } from "@dprint/formatter";
import { getBuffer } from "@dprint/ini";

const formatter = createFromBuffer(getBuffer());

console.log(
  formatter.formatText({
    filePath: "file.ini",
    fileText: "[server]\nhost=0.0.0.0\n",
  }),
);
```
