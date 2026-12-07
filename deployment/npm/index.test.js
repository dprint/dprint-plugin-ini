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

// files written by git are indented with tabs by default, like git writes them
assert.strictEqual(
  formatter.formatText({
    filePath: ".gitconfig",
    fileText: "[user]\n  name = Someone\n",
  }),
  "[user]\n\tname = Someone\n",
);

assert.deepStrictEqual(formatter.getFileMatchingInfo(), {
  fileExtensions: ["ini", "cnf", "editorconfig", "gitconfig", "lektorproject"],
  fileNames: [
    ".coveragerc",
    ".editorconfig",
    ".flake8",
    ".gitconfig",
    ".gitmodules",
    ".npmrc",
    ".pylintrc",
    ".shellcheckrc",
    "buildozer.spec",
    "gitconfig",
    "pylintrc",
    "setup.cfg",
    "vlcrc",
  ],
  additive: false,
});
