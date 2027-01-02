# Interface acceptance vectors

Each JSON file has a numeric `format` (1, or 2 for `history.json`) and a `cases`
array. Refuse files with an unknown format number. Reject unknown keys and role
spellings. The four role strings are `required`, `provided`, `both` and
`unknown`. The last represents an unrecognised runtime role. Only `required`
sets the requires-only flag.

- In `rules.json`, each named case has a `platform` and an `app` for one catalog
  name. Each has a catalog `hash` and an `interfaces` array. Every hash is a
  byte repeated 32 times. A null or omitted interface hash is absent. Match rows
  by `number`. Platform rows list earlier hashes in `compatible` and may name
  the `outer` number of a nested instance. The platform also lists `retired`
  numbers. Each app row gives its `role` and `expected` verdict.
- In `sources.json`, `platform` and `app` map relative file paths to UTF-8 text.
  Compile each tree separately and emit its `demo` catalog. Each entry in `uses`
  names an app interface by `name` and gives its `role` and `expected` verdict.
  Read its number and hash from the app descriptor.

One rule case holds rows that no toolchain writes: a nested instance with a hash
of its own, and a number that is both listed and retired. A reader must refuse
both, whatever the role. Equal catalog hashes accept without a lookup of the
number, and a table without hashes gives `whole` for such a number too.

`history.json` has format 2, and holds the cases that need the earlier hashes of
an interface. Each entry of `versions` is one version of the workspace; its
`files` replace those of the version before. In one directory, for each version
in order:

1. delete each file of the version before that `files` does not name, then write
   `files`;
2. run `ridl lock`, with `--retire NAME` when the version has `retire`;
3. run `ridl baseline`;
4. when the version has `"stale": true`, put back the `demo.interfaces` file
   that was in `.ridl/baseline/` before step 3, as a release that does not know
   the file leaves it;
5. run `ridl build --emit catalog` and keep the catalog of `demo`.

The last catalog is the platform. Each entry of `uses` is an interface of an
app: `app` is the index of the version that the app was built from, and the
other keys are those of `sources.json`.

Apply the [acceptance rule](../src/acceptance.rs) in order. Check catalog
equality first, then compare interfaces if both tables carry hashes. Otherwise
expect `whole` for the entire table. The other verdicts are `accepted` and
`refused`. The expected values are hand-written.
