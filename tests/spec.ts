// A small shared runner for the UI suites. Browser tests use the real DOM.
type Work = () => unknown;
type Test = { name: string; run: Work; setup: Work[]; cleanup: Work[] };
const suites = new Map<string, Test[]>();
let assertions = 0;

function equal(a: unknown, b: unknown): boolean {
    if (Object.is(a, b)) return true;
    if (a === null || b === null || typeof a !== "object" || typeof b !== "object") return false;
    const left = a as Record<string, unknown>;
    const right = b as Record<string, unknown>;
    if (Array.isArray(a) !== Array.isArray(b) || left.length !== right.length) return false;
    if (typeof Node !== "undefined" && (a instanceof Node || b instanceof Node)) return false;
    // Match Vitest's non-strict toEqual on absent optional fields.
    const keys = Object.keys(left).filter(k => left[k] !== undefined);
    return keys.length === Object.keys(right).filter(k => right[k] !== undefined).length && keys.every((k) => Object.hasOwn(b, k) && equal(left[k], right[k]));
}
function show(value: unknown) {
    try {
        return (JSON.stringify(value, (_k, v) => typeof v === "bigint" ? v + "n" : v) ?? String(value)).slice(0, 350);
    } catch { return String(value); }
}
function check(value: unknown, negative = false, context = "") {
    const includes = (item: unknown) => {
        if (typeof value === "string") return value.includes(String(item));
        if (Array.isArray(value)) return value.includes(item);
        throw Error("Expected a string or array, received " + show(value));
    };
    const assert = (ok: boolean, label: string) => {
        assertions++;
        if (negative === ok) throw Error((context ? context + " — " : "") + "Expected " + show(value) + (negative ? " not " : " ") + label);
    };
    return {
        get not(): ReturnType<typeof check> { return check(value, !negative, context); },
        toEqual: (v: unknown) => assert(equal(value, v), "to equal " + show(v)),
        toBe: (v: unknown) => assert(Object.is(value, v), "to be " + show(v)),
        toMatch: (v: string | RegExp) => assert(typeof v === "string" ? includes(v) : v.test(String(value)), "to match " + v),
        toHaveLength: (length: number) => assert((value as {length?: number} | null)?.length === length, "to have length " + length),
        toBeGreaterThan: (v: number) => assert(typeof value === "number" && value > v, "to be greater than " + v),
        toBeNull: () => assert(value === null, "to be null"),
        toBeTruthy: () => assert(Boolean(value), "to be truthy"),
        toBeUndefined: () => assert(value === undefined, "to be undefined"),
        toContain: (v: unknown) => assert(includes(v), "to include " + show(v)),
    };
}
const expect = (value: unknown, label?: string) => check(value, false, label);

export function suite(file: string) {
    const tests: Test[] = [];
    suites.set(file, tests);
    let group = "";
    const setup: Work[] = [];
    const cleanup: Work[] = [];
    const add = (label: string, run: Work) =>
        tests.push({ name: group ? group + " › " + label : label, run, setup: [...setup], cleanup: [...cleanup].reverse() });
    return {
        expect,
        describe(label: string, define: () => void) {
            const count = cleanup.length;
            const starts = setup.length;
            const parent = group;
            group = parent ? parent + " › " + label : label;
            define();
            cleanup.length = count;
            group = parent;
            setup.length = starts;
        },
        beforeEach: (fn: Work) => setup.push(fn),
        afterEach: (fn: Work) => cleanup.push(fn),
        it: add,
    };
}

export async function run() {
    const host = globalThis as typeof globalThis & {
        __psideDiscover?: boolean;
        __psideFilter?: [string, string][];
        __psideTests?: unknown;
    };
    const filter = host.__psideFilter;
    const discover = host.__psideDiscover;
    const results = [];
    const errors: string[] = [];
    assertions = 0;
    const start = performance.now();
    for (const [name, tests] of suites) {
        const began = performance.now();
        const before = assertions;
        const checks: {name: string; assertions?: number; error?: string}[] = [];
        for (const test of tests) {
            if (discover) {
                checks.push({name: test.name});
                continue;
            }
            if (filter && !filter.some(([s,c]) => s === name && c === test.name)) continue;
            const count = assertions;
            const failures = [];
            try {
                for (const begin of test.setup) await begin();
                await test.run();
                if (count === assertions) throw Error("No assertions were made");
            } catch (e) { failures.push(String(e)); }
            for (const end of test.cleanup) {
                try { await end(); } catch (e) { failures.push(String(e)); }
            }
            const error = failures.join(" · ");
            if (error) errors.push(name + " › " + test.name + " — " + error);
            checks.push({ name: test.name, assertions: assertions - count, error });
        }
        results.push({
            name, checks, assertions: assertions - before, skipped: tests.length - checks.length,
            passed: discover ? 0 : checks.filter((t) => !t.error).length, total: checks.length, ms: performance.now() - began,
        });
    }
    const total = results.reduce((n, x) => n + x.total, 0);
    const skipped = results.reduce((n, x) => n + x.skipped, 0);
    host.__psideTests = {
        status: errors.length ? "failed" : "passed",
        ms: performance.now() - start, total, skipped, assertions,
        passed: discover ? 0 : total - errors.length,
        failed: errors.length, errors, suites: results,
    };
}
