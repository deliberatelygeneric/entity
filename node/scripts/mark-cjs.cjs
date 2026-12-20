// Mark dist/cjs as CommonJS (the package root is "type": "module").
const fs = require("node:fs");
fs.writeFileSync("dist/cjs/package.json", JSON.stringify({ type: "commonjs" }) + "\n");
