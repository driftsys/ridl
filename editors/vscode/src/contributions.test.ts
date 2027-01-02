import { strict as assert } from "node:assert";
import * as fs from "node:fs";
import * as path from "node:path";
import { test } from "node:test";

// The compiled test runs from out/, so the extension root is one level up.
const ROOT = path.join(__dirname, "..");

function readJson(relative: string): any {
  return JSON.parse(fs.readFileSync(path.join(ROOT, relative), "utf8"));
}

// rsdl reference §2: the eight rsdl keywords, and the rsdl v0.1 words it retires.
const RSDL_KEYWORDS = ["system", "component", "distribution", "deployment", "machine", "offers", "requires", "for"];
const RETIRED_WORDS = [
  "provides",
  "instance",
  "assurance",
  "target",
  "place",
  "on",
  "transport",
  "bundle",
  "time",
  "base",
  "redundant",
  "supervise",
  "degraded",
];

test("the manifest contributes the rsdl language with its grammar", () => {
  const manifest = readJson("package.json");
  const language = manifest.contributes.languages.find((entry: { id: string }) => entry.id === "rsdl");
  assert.ok(language, "an rsdl language entry");
  assert.deepEqual(language.extensions, [".rsdl"]);
  const grammar = manifest.contributes.grammars.find((entry: { language: string }) => entry.language === "rsdl");
  assert.ok(grammar, "an rsdl grammar entry");
  assert.equal(grammar.scopeName, "source.rsdl");
  assert.equal(readJson(grammar.path).scopeName, "source.rsdl");
});

test("the manifest contributes a marketplace icon", () => {
  const manifest = readJson("package.json");
  assert.equal(manifest.icon, "images/icon.png");
  const png = fs.readFileSync(path.join(ROOT, manifest.icon));
  assert.deepEqual([...png.subarray(0, 8)], [137, 80, 78, 71, 13, 10, 26, 10], "the marketplace icon is a PNG");
  assert.equal(png.readUInt32BE(16), 128, "the marketplace icon is 128 pixels wide");
  assert.equal(png.readUInt32BE(20), 128, "the marketplace icon is 128 pixels high");

  const svg = fs.readFileSync(path.join(ROOT, "images/icon.svg"), "utf8");
  assert.match(svg, /width="128" height="128" viewBox="0 0 128 128"/, "the editable source uses the same canvas");
});

test("the rsdl grammar scopes the keys of an attribute block", () => {
  const grammar = readJson("syntaxes/rsdl.tmLanguage.json");
  const includes = (patterns: { include?: string }[]) => patterns.map((pattern) => pattern.include);
  assert.ok(includes(grammar.patterns).includes("#attributes"), "the file includes the attribute block");
  const attributes = grammar.repository.attributes;
  assert.deepEqual([attributes.begin, attributes.end], ["\\[", "\\]"]);
  assert.ok(includes(attributes.patterns).includes("#backend-key"), "a block holds backend keys");
  assert.ok(includes(attributes.patterns).includes("#owned-key"), "a block holds rsdl-owned keys");
  assert.ok(new RegExp(grammar.repository["backend-key"].match).test("linux.cpuset"), "`linux.cpuset`");
  const owned = new RegExp(`^(?:${grammar.repository["owned-key"].match})$`);
  for (const key of ["instances", "external", "tier", "depth", "slots", "budget", "file", "labels", "deprecated"]) {
    assert.ok(owned.test(key), `\`${key}\` is an rsdl-owned key`);
  }
  for (const word of ["cpuset", "rustCrate", "instance", "depths", "files", "name"]) {
    assert.ok(!owned.test(word), `\`${word}\` is not an rsdl-owned key`);
  }
});

test("the rsdl grammar highlights the rsdl keywords and no retired word", () => {
  const grammar = readJson("syntaxes/rsdl.tmLanguage.json");
  const keywordRules = Object.entries(grammar.repository)
    .filter(([name]) => name.startsWith("keywords-"))
    .map(([, rule]) => new RegExp(`^(?:${(rule as { match: string }).match})$`));
  const highlighted = (word: string) => keywordRules.some((rule) => rule.test(word));
  for (const word of RSDL_KEYWORDS) {
    assert.ok(highlighted(word), `\`${word}\` is highlighted as a keyword`);
  }
  for (const word of RETIRED_WORDS) {
    assert.ok(!highlighted(word), `\`${word}\` is not highlighted as a keyword`);
  }
});

test("the typl grammar highlights `open` only directly before enum or enumset", () => {
  const grammar = readJson("syntaxes/typl.tmLanguage.json");
  // The rule only highlights when the top-level patterns include it. The
  // repository has no tokenizer dependency, so the include and the regex are
  // asserted separately.
  assert.ok(
    grammar.patterns.some((pattern: { include?: string }) => pattern.include === "#keywords-modifier"),
    "the top-level patterns include the modifier rule",
  );
  const modifier = new RegExp(grammar.repository["keywords-modifier"].match, "g");
  const matches = (text: string) => [...text.matchAll(modifier)].map((match) => match[0]);
  assert.deepEqual(matches("open enum Mode {}"), ["open"]);
  assert.deepEqual(matches("internal open enumset Flags {}"), ["internal", "open"]);
  assert.deepEqual(matches("const open : integer = 1"), []);
  assert.deepEqual(matches("struct S { open : bool }"), []);
  assert.deepEqual(matches("open enumerate"), []);
});

test("the typl grammar highlights `matches`, and not `match`, before a regex", () => {
  const grammar = readJson("syntaxes/typl.tmLanguage.json");
  const rules: { name: string; match: string }[] = grammar.patterns
    .flatMap((pattern: { include: string }) => {
      const rule = grammar.repository[pattern.include.slice(1)];
      return rule?.patterns ?? [rule];
    })
    .filter((rule: { match?: string } | undefined) => rule?.match);
  const scopes = (word: string) =>
    rules.filter((rule) => new RegExp(`^(?:${rule.match})$`).test(word)).map((rule) => rule.name);
  assert.deepEqual(scopes("matches"), ["keyword.other.typl"]);
  assert.deepEqual(scopes("match"), []);
  assert.deepEqual(scopes(String.raw`/[^\]\/]+/`), ["string.regexp.typl"]);
});

test("auto_install_is_application_scoped_and_trust_is_limited", () => {
  const manifest = readJson("package.json");
  assert.deepEqual(manifest.contributes.configuration.properties["ridl.toolchain.autoInstall"], {
    type: "boolean",
    default: true,
    scope: "application",
    description: "Automatically install a missing workspace RIDL release.",
  });
  assert.deepEqual(manifest.capabilities, {
    untrustedWorkspaces: {
      supported: "limited",
      description:
        "In Restricted Mode, RIDL starts no language server and no MCP server. It only checks whether the release a workspace pins is installed, and offers to install it.",
      restrictedConfigurations: ["ridl.serverPath", "ridl.toolchain.autoInstall"],
    },
  });
});
test("manifest_workspace_activation_enables_pin_actions", () => {
  assert.ok(readJson("package.json").activationEvents?.includes("workspaceContains:**/ridl.toml"));
});

test("the manifest enables the install-to-PATH command only in a trusted workspace", () => {
  const manifest = readJson("package.json");
  const command = manifest.contributes.commands.find(
    (entry: { command: string }) => entry.command === "ridl.installToPath",
  );
  assert.ok(command, "an install-to-PATH command entry");
  assert.equal(command.enablement, "isWorkspaceTrusted");
});
