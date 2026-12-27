// Checks the queries against the schema that GitHub publishes, and works out
// what they cost with GitHub's published formula. Talks to no server.
//
//   npm install --no-save graphql@16 @octokit/graphql-schema@16
//   cargo run --example queries | node tools/check-queries.mjs [samples-dir]
//
// With a directory, also writes one generated answer per query there. The test
// `answers_with_the_real_shape` reads them back.

import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import {
  buildSchema, getNullableType, isAbstractType, isEnumType, isListType,
  isNonNullType, isObjectType, parse, validate, visit, visitWithTypeInfo, TypeInfo, graphqlSync,
} from "graphql";

const schema = buildSchema(
  readFileSync("node_modules/@octokit/graphql-schema/schema.graphql", "utf8"),
);
const queries = JSON.parse(readFileSync(0, "utf8"));
const samples = process.argv[2];

const variables = {
  organizations: {},
  list: { open: "is:pr", merged: "is:pr", month: "is:pr", ours: "is:pr", limited: true, first: 50 },
  page: { q: "is:pr", first: 50, after: "x" },
  watch: { ids: Array(100).fill("x") },
  detail: { ids: Array(10).fill("x"), threads: 30 },
  checks: { ids: Array(20).fill("x") },
  others: { owner: "o", name: "r", after: null },
};

// One request per connection, times the items of the connections around it,
// divided by 100 and at least 1.
function cost(document, vars) {
  const fragments = Object.fromEntries(
    document.definitions.filter((d) => d.kind === "FragmentDefinition").map((d) => [d.name.value, d]),
  );
  const value = (v) => (v.kind === "Variable" ? vars[v.name.value] : Number(v.value));
  const walk = (set, times) =>
    set.selections.reduce((sum, s) => {
      if (s.kind === "FragmentSpread") return sum + walk(fragments[s.name.value].selectionSet, times);
      if (s.kind === "InlineFragment") return sum + walk(s.selectionSet, times);
      if (!s.selectionSet) return sum;
      const size = s.arguments.find((a) => ["first", "last"].includes(a.name.value));
      if (size) return sum + times + walk(s.selectionSet, times * value(size.value));
      if (s.name.value === "nodes" && s.arguments.length) {
        return sum + walk(s.selectionSet, times * vars.ids.length);
      }
      return sum + walk(s.selectionSet, times);
    }, 0);
  const op = document.definitions.find((d) => d.kind === "OperationDefinition");
  const requests = walk(op.selectionSet, 1);
  return { requests, points: Math.max(1, Math.round(requests / 100)) };
}

// Fills every field with a value of its type, taking each union member in turn.
let turn = 0;
function value(type) {
  if (isNonNullType(type)) type = getNullableType(type);
  if (isListType(type)) return [0, 1, 2].map(() => value(type.ofType));
  // Only ids of pull requests are ever asked for.
  if (type.name === "Node") return { __typename: "PullRequest" };
  if (isAbstractType(type)) {
    const all = schema.getPossibleTypes(type);
    const of = wanted.length ? all.filter((t) => wanted.includes(t.name)) : all;
    const pick = (of.length ? of : all)[turn++ % (of.length || all.length)];
    return { __typename: pick.name };
  }
  if (isEnumType(type)) {
    const all = type.getValues();
    return all[turn++ % all.length].value;
  }
  if (isObjectType(type)) return { __typename: type.name };
  return { Int: 7, Boolean: turn++ % 2 === 0, DateTime: "2026-01-02T03:04:05Z", URI: "https://github.com/a/b" }[
    type.name
  ] ?? "text";
}
const wanted = [];

let bad = 0;
for (const [name, text] of Object.entries(queries)) {
  const document = parse(text);
  const errors = validate(schema, document);
  const old = [];
  const info = new TypeInfo(schema);
  visit(document, visitWithTypeInfo(info, {
    Field() {
      const f = info.getFieldDef();
      if (f?.deprecationReason) old.push(f.name);
    },
  }));
  const c = cost(document, variables[name]);
  console.log(`${name}: ${errors.length ? "INVALID" : "valid"}, ${c.requests} requests, ${c.points} point(s)`);
  for (const e of errors) console.log("  " + e.message);
  if (old.length) console.log("  deprecated: " + old.join(", "));
  bad += errors.length + old.length;

  if (samples && !errors.length) {
    wanted.length = 0;
    const note = (n) => void wanted.push(n.typeCondition.name.value);
    visit(document, { InlineFragment: note, FragmentDefinition: note });
    const { data, errors: e } = graphqlSync({
      schema, source: text, variableValues: variables[name],
      fieldResolver: (source, _args, _ctx, i) =>
        i.fieldName in (source ?? {}) ? source[i.fieldName] : value(i.returnType),
      typeResolver: (v) => v.__typename,
    });
    if (e) { console.log("  " + e[0].message); bad++; }
    writeFileSync(join(samples, `${name}.json`), JSON.stringify({ data }));
  }
}
process.exit(bad ? 1 : 0);
