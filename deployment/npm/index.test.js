// @ts-check
const assert = require("assert");
const createFromBuffer = require("@dprint/formatter").createFromBuffer;
const getBuffer = require("./index").getBuffer;

const formatter = createFromBuffer(getBuffer());

assert.strictEqual(
  formatter.formatText({
    filePath: "file.ini",
    fileText: "[server]\n  host=0.0.0.0\nport   =   8080\n\n\n[logging]\nlevel=info\n",
  }),
  "[server]\n  host = 0.0.0.0\n  port = 8080\n\n[logging]\nlevel = info\n",
);

assert.strictEqual(
  formatter.formatText({
    filePath: ".editorconfig",
    fileText: "root=true\n[*]\nindent_style=space\n",
  }),
  "root = true\n[*]\nindent_style = space\n",
);
