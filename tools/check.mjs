// Optional command-line diagnostics. PsiDE never needs to run project code to build Mail.
import assert from "node:assert/strict";
import {readFile} from "node:fs/promises";
import {join, resolve} from "node:path";
import {fileURLToPath, pathToFileURL} from "node:url";

const root = fileURLToPath(new URL("../", import.meta.url));
const [sdk = process.env.PSIDE_SDK, release] = process.argv.slice(2);
if (!sdk) throw new Error("Usage: node tools/check.mjs PATH_TO_PSiDE_SDK [MAIL_BUILD_DIRECTORY]");
const load = file => import(pathToFileURL(resolve(sdk, file)).href);
const {readTree} = await load("host.mjs");
const {checkTypes} = await load("typecheck.mjs");
const project = await readTree(root);
const report = await checkTypes(project);
console.log(report.message);
if (!report.ok || !report.checked) process.exitCode = 1;

if (release) {
    const {generateDocs, readDocs} = await load("schema-docs.mjs");
    for (const [name, service] of [["mail", "mail"], ["mail-rpc", "mail+1"]]) {
        const bytes = await readFile(join(release, "schema", name + ".json"));
        const {schema} = JSON.parse(bytes.toString("utf8"));
        assert.equal(schema.service, service);
        const path = "docs/" + name + ".rs";
        const sources = [{path, language: "rust", data: project.get(path)}];
        const encoded = await generateDocs(bytes, sources, project);
        const docs = await readDocs(encoded, bytes);
        const actions = Object.keys(schema.actions).sort();
        assert.deepEqual(Object.keys(docs.actions).sort(), actions);
        for (const action of actions) {
            const row = docs.actions[action];
            for (const key of ["description", "auth", "returns", "example"])
                assert.ok(row[key], service + "." + action + " needs " + key);
        }
        const types = schema.types.types.filter(t => !t.name.startsWith("@"));
        for (const type of types) {
            const doc = docs.types[type.name];
            assert.ok(doc?.description, "Missing type " + type.name);
            const fields = type.type.value.Object?.members ?? [];
            assert.deepEqual(doc.params.map(p => p.name), fields.map(f => f.name));
        }
        console.log(service, actions.length, "actions,", types.length, "types,", docs.schemaSha256);
    }
}
