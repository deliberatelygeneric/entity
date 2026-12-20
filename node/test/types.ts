// Compile-only check that the published type declarations resolve and are usable.
import { Entity, EntityError, encode, generate, parse, type Parsed } from "@deliberatelygeneric/entityid";

const g: Entity = new Entity({ node: 1, epoch: 0, clock: () => Date.now(), sequenceStart: () => 0 });
const id: string = g.generate("user") + generate("x") + g.secret("sk") + encode("x", 1n) + encode("x", 1);
const p: Parsed = parse(id);
const v: bigint = p.value + g.nextId();
const d: Date = p.date;
const ok: boolean = g.isValid(id, "user") && !(new EntityError("x") instanceof TypeError);
void [v, d, ok];
