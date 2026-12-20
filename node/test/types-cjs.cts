// Compile-only check of the CommonJS type declarations.
import entityid = require("@deliberatelygeneric/entityid");

const g: entityid.Entity = new entityid.Entity({ node: 1 });
const p: entityid.Parsed = entityid.parse(g.generate("user"));
const v: bigint = p.value;
void v;
