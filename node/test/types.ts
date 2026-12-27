// Compile-only check that the published type declarations resolve and are usable.
import {
  Entity,
  EntityError,
  decode,
  encode,
  generate,
  isValid,
  parse,
  secret,
  type Id,
  type Parsed,
} from "@deliberatelygeneric/entityid";

const g: Entity = new Entity({ node: 1, epoch: 0, clock: () => Date.now(), sequenceStart: () => 0 });
const id: string = g.generate("user") + generate("x") + g.secret("sk") + encode("x", 1n) + encode("x", 1);
const p: Parsed = parse(id);
const v: bigint = p.value + g.nextId();
const n: bigint = decode("user", id);
const d: Date = p.date;
const ok: boolean = g.isValid(id, "user") && !(new EntityError("x") instanceof TypeError);
void [v, n, d, ok];

// Prefix types are opt-in: ordinary calls still return a plain string.
let reassigned = generate("user");
reassigned = "anything";
const list = [generate("user"), g.secret("sk"), encode("x", 1)];
list.push("anything");
const mocked: ReturnType<typeof generate> = "anything";

const userId: Id<"user"> = generate<"user">("user");
const orderId: Id<"order"> = g.generate<"order">("order");
const key: Id<"api_key"> = secret<"api_key">("api_key");
const stored: Id<"user"> = encode<"user">("user", 1n);
const plain: string = userId + "";

// @ts-expect-error an order ID is not a user ID
const wrongType: Id<"user"> = orderId;
// @ts-expect-error api_key is not api
const wrongPrefix: Id<"api"> = key;
const annotated: Id<"user"> = generate("user"); // the annotation opts in too
// @ts-expect-error the argument must match the annotation
const mismatched: Id<"user"> = generate("order");
// @ts-expect-error a prefix only known at run time can't be checked
const dynamic: Id<"user"> = generate(plain);
// @ts-expect-error a plain string has not been checked
const unchecked: Id<"user"> = plain;
// @ts-expect-error the argument must match the type
generate<"user">("order");

declare const input: unknown;
if (isValid<"user">(input, "user")) {
  const checked: Id<"user"> = input;
  void checked;
}
// Without the type argument, isValid is a plain check, as in 1.1.0.
const users = [plain].filter((i) => isValid(i, "user"));
users.push("anything");
if (isValid(plain, "user")) new Set([plain]).has("anything");
if (g.isValid(plain, "user")) new Set([plain]).has("anything");
// Test doubles need a cast.
const fake = ((prefix: string) => prefix + "_x") as typeof generate;
void [users, fake];

const text: string = "user_00000000000";
if (!g.isValid(text, "user")) text.length; // still a string when the check fails
void [reassigned, list, mocked, stored, plain, wrongType, wrongPrefix, annotated, mismatched, dynamic, unchecked];
