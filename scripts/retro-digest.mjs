#!/usr/bin/env node
// Deterministic inputs for the process retro in docs/workflow.md ("Process retro").
//   digest <TNN.FNN>  one feature's Claude and Codex transcripts -> .bench-artifacts/retro/<id>.json
//   due               closures since the last retro record, against the threshold
//   aggregate [IDs]   one markdown report over the uncovered features' digests
//   show <file:line>  one compact line per transcript record around a digest locator
import { execFileSync } from 'node:child_process';
import { closeSync, existsSync, mkdirSync, openSync, readdirSync, readFileSync, readSync, statSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { basename, join } from 'node:path';

const FEATURE = /^T\d{2}\.F\d{2}$/;
const CLOSURE = /\bclose (T\d{2}\.F\d{2})\b/;
const RETROS = 'docs/progress/retros';
const DEFAULT_THRESHOLD = 6;
const LARGE_RESULT_CHARS = 20_000;
// The telemetry commit rule: the producer enforces a byte cap and marks a capped record incomplete.
const DIGEST_CAP_BYTES = 64 * 1024;
// A Codex rollout's brief sits after its base instructions, within the first few hundred KB.
const CODEX_HEAD_BYTES = 1024 * 1024;
const CAP = { errors: 20, rereads: 20, families: 40, repeated: 20, large: 10, recurring: 40, sequences: 15 };
const SHRUNK = { errors: 5, rereads: 5, families: 15, repeated: 5, large: 3, recurring: 15, sequences: 5 };
const CODEX_UNAVAILABLE = ['rereads', 'hook_blocks', 'advisor_calls', 'model_expectation'];

function fail(message) {
  process.stderr.write(`retro-digest: ${message}\n`);
  process.exit(1);
}

function parseArgs(argv) {
  const options = { positional: [] };
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg.startsWith('--')) {
      const value = argv[i + 1];
      if (value === undefined) fail(`${arg} needs a value`);
      options[arg.slice(2)] = value;
      i += 1;
    } else {
      options.positional.push(arg);
    }
  }
  return options;
}

function git(root, ...args) {
  return execFileSync('git', ['-C', root, ...args], { encoding: 'utf8' }).trim();
}

// The main checkout, not a feature worktree: Claude keys transcripts on the session's start directory.
function mainCheckout(root) {
  const first = git(root, 'worktree', 'list', '--porcelain').split('\n')[0];
  return first.replace(/^worktree /, '');
}

function parseLines(text, { partialTail = false } = {}) {
  const out = [];
  const lines = text.split('\n');
  if (partialTail) lines.pop();
  lines.forEach((line, index) => {
    if (!line) return;
    try {
      out.push({ line: index + 1, record: JSON.parse(line) });
    } catch {
      // A partially written last line of a live transcript is skipped.
    }
  });
  return out;
}

function records(file) {
  return parseLines(readFileSync(file, 'utf8'));
}

function head(file, bytes) {
  const fd = openSync(file, 'r');
  try {
    const buffer = Buffer.alloc(Math.min(bytes, statSync(file).size));
    const read = readSync(fd, buffer, 0, buffer.length, 0);
    return buffer.toString('utf8', 0, read);
  } finally {
    closeSync(fd);
  }
}

function increment(map, key, by = 1) {
  map[key] = (map[key] ?? 0) + by;
}

// A count with the first place it was seen, so a retro can open the record behind it.
function tally(map, key, loc) {
  map[key] ??= { count: 0, loc };
  map[key].count += 1;
}

function top(map, limit) {
  return Object.fromEntries(Object.entries(map).sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0])).slice(0, limit));
}

function ranked(map, minimum, limit, name) {
  return Object.entries(map)
    .filter(([, value]) => value.count >= minimum)
    .sort((a, b) => b[1].count - a[1].count || a[0].localeCompare(b[0]))
    .slice(0, limit)
    .map(([key, value]) => ({ [name]: key, ...value }));
}

// --- command normalization -------------------------------------------------

const SUBCOMMAND = new Set(['git', 'cargo', 'make', 'npm', 'npx', 'node', 'gh', 'codex', 'python3', 'sh']);
const ASSIGNMENT = /^[A-Za-z_][A-Za-z0-9_]*=\S*$/;

// Drops `cd`, `export` and leading VAR=value boilerplate; returns the command that remains.
function normalize(command) {
  let boilerplate = false;
  const kept = [];
  for (const raw of command.split(/&&|;|\n/)) {
    const tokens = raw.trim().split(/\s+/).filter(Boolean);
    while (tokens.length > 0 && ASSIGNMENT.test(tokens[0])) {
      tokens.shift();
      boilerplate = true;
    }
    if (tokens.length === 0) continue;
    if (tokens[0] === 'cd' || tokens[0] === 'export') {
      boilerplate = true;
      continue;
    }
    kept.push(tokens.join(' '));
  }
  const text = kept.join('; ').slice(0, 160);
  const tokens = (kept[0] ?? '').split(' ');
  const first = basename(tokens[0] ?? '');
  const family = SUBCOMMAND.has(first) && tokens[1] && !tokens[1].startsWith('-') ? `${first} ${tokens[1]}` : tokens[0] ?? '';
  const wait = /^(until|while|for)\b/.test(kept[0] ?? '') && /\bsleep\b/.test(command);
  return { text, family, boilerplate, wait };
}

function emptySession(source, file) {
  return {
    source,
    file,
    role: '',
    first_loc: null,
    models: new Set(),
    start: null,
    end: null,
    turns: 0,
    context_tokens: 0,
    output_tokens: 0,
    advisor_calls: 0,
    tool_calls: {},
    bash_families: {},
    commands: {},
    sequence: [],
    prefix_boilerplate: 0,
    wait_loops: 0,
    wait_loc: null,
    reads: {},
    errors: [],
    error_count: 0,
    hooks: {},
    large_results: [],
    spills: 0,
    unavailable: [],
  };
}

function seeTime(session, timestamp) {
  if (!timestamp) return;
  if (!session.start || timestamp < session.start) session.start = timestamp;
  if (!session.end || timestamp > session.end) session.end = timestamp;
}

function seeCommand(session, command, loc) {
  const normalized = normalize(command);
  increment(session.bash_families, normalized.family);
  tally(session.commands, normalized.text, loc);
  session.sequence.push({ family: normalized.family, loc });
  if (normalized.boilerplate) session.prefix_boilerplate += 1;
  if (normalized.wait) {
    session.wait_loops += 1;
    session.wait_loc ??= loc;
  }
}

function seeResult(session, text, loc, isError) {
  if (isError) {
    session.error_count += 1;
    if (session.errors.length < CAP.errors) session.errors.push({ loc, text: text.split('\n')[0].slice(0, 200) });
  }
  if (text.length > LARGE_RESULT_CHARS) session.large_results.push({ loc, chars: text.length });
  if (text.includes('tool-results/')) session.spills += 1;
}

function resultText(content) {
  if (typeof content === 'string') return content;
  if (Array.isArray(content)) return content.map((part) => part.text ?? '').join('\n');
  return '';
}

// --- Claude transcripts ----------------------------------------------------

function goalSession(file, id) {
  const goal = new RegExp(`(^|\\n)\\s*(<pasted_content[^>]*>\\s*)?/goal Roadmap feature ${id.replace('.', '\\.')}\\b`);
  const text = readFileSync(file, 'utf8');
  if (!text.includes(id)) return false;
  return parseLines(text).some(({ record }) => record.type === 'user' && typeof record.message?.content === 'string' && goal.test(record.message.content));
}

function readClaude(file, session) {
  const usageSeen = new Set();
  const agentCalls = {};
  for (const { line, record } of records(file)) {
    const loc = `${file}:${line}`;
    seeTime(session, record.timestamp);
    if (record.type === 'assistant' && record.message) {
      const message = record.message;
      session.first_loc ??= loc;
      if (message.model) session.models.add(message.model);
      if (!usageSeen.has(message.id)) {
        usageSeen.add(message.id);
        session.turns += 1;
        const usage = message.usage ?? {};
        session.context_tokens += (usage.input_tokens ?? 0) + (usage.cache_creation_input_tokens ?? 0) + (usage.cache_read_input_tokens ?? 0);
        session.output_tokens += usage.output_tokens ?? 0;
      }
      for (const block of message.content ?? []) {
        if (block.type === 'server_tool_use' && block.name === 'advisor') session.advisor_calls += 1;
        if (block.type !== 'tool_use') continue;
        increment(session.tool_calls, block.name);
        if (block.name === 'Bash') seeCommand(session, block.input?.command ?? '', loc);
        if (block.name === 'Read' && block.input?.file_path) tally(session.reads, block.input.file_path, loc);
        if (block.name === 'Agent') agentCalls[block.id] = block.input ?? {};
      }
    }
    if (record.type === 'user' && Array.isArray(record.message?.content)) {
      for (const block of record.message.content) {
        if (block.type === 'tool_result') seeResult(session, resultText(block.content), loc, block.is_error === true);
      }
    }
    if (record.attachment?.type === 'hook_blocking_error') tally(session.hooks, record.attachment.hookName ?? 'unknown', loc);
  }
  return agentCalls;
}

function definitionModel(agentsDir, agentType) {
  const file = join(agentsDir, `${agentType}.md`);
  if (!existsSync(file)) return null;
  const match = readFileSync(file, 'utf8').match(/^---\n[\s\S]*?^model:\s*(\S+)/m);
  return match ? match[1] : null;
}

function claudeSessions(id, claudeDir, agentsDir) {
  if (!existsSync(claudeDir)) return [];
  const sessions = [];
  for (const name of readdirSync(claudeDir).filter((entry) => entry.endsWith('.jsonl')).sort()) {
    const file = join(claudeDir, name);
    if (!goalSession(file, id)) continue;
    const main = emptySession('claude', file);
    main.role = 'orchestrator';
    const agentCalls = readClaude(file, main);
    sessions.push(main);
    const subagents = join(claudeDir, name.replace(/\.jsonl$/, ''), 'subagents');
    if (!existsSync(subagents)) continue;
    const children = [];
    for (const child of readdirSync(subagents).filter((entry) => entry.endsWith('.jsonl')).sort()) {
      const childFile = join(subagents, child);
      const metaFile = childFile.replace(/\.jsonl$/, '.meta.json');
      const meta = existsSync(metaFile) ? JSON.parse(readFileSync(metaFile, 'utf8')) : {};
      const session = emptySession('claude', childFile);
      session.role = meta.agentType ?? 'subagent';
      session.description = meta.description ?? '';
      session.definition_model = meta.agentType ? definitionModel(agentsDir, meta.agentType) : null;
      session.requested_model = agentCalls[meta.toolUseId]?.model ?? null;
      readClaude(childFile, session);
      children.push(session);
    }
    children.sort((a, b) => (a.start ?? '').localeCompare(b.start ?? ''));
    sessions.push(...children);
  }
  return sessions;
}

// --- Codex transcripts -----------------------------------------------------

function walk(dir) {
  if (!existsSync(dir)) return [];
  const out = [];
  for (const entry of readdirSync(dir).sort()) {
    const path = join(dir, entry);
    if (statSync(path).isDirectory()) out.push(...walk(path));
    else if (entry.endsWith('.jsonl')) out.push(path);
  }
  return out;
}

function userTexts(entries) {
  return entries
    .filter(({ record }) => record.type === 'response_item' && record.payload?.type === 'message' && record.payload.role === 'user')
    .map(({ record }) => (record.payload.content ?? []).map((part) => part.text ?? '').join('\n'))
    .filter((text) => !text.startsWith('# AGENTS.md instructions'));
}

// A session belongs to a feature only by its canonical identity: the feature's goal prompt, or a
// fixed review brief whose heading names it. A mere mention (a dependency, a discussion) does not.
function codexRole(texts, id) {
  const escaped = id.replace('.', '\\.');
  const goal = new RegExp(`roadmap feature ${escaped} is complete`, 'i');
  const heading = new RegExp(`^# (.+?):\\s*${escaped}\\s*$`, 'm');
  for (const text of texts) {
    if (goal.test(text)) return 'codex: orchestrator';
    const match = text.match(heading);
    if (match) return `codex: ${match[1].trim()}`;
  }
  return null;
}

function commandsFromCall(payload) {
  if (payload.type === 'custom_tool_call') {
    return [...String(payload.input ?? '').matchAll(/cmd\s*:\s*"((?:[^"\\]|\\.)*)"/g)].map((match) => JSON.parse(`"${match[1]}"`));
  }
  if (payload.type === 'function_call') {
    try {
      const args = JSON.parse(payload.arguments ?? '{}');
      const command = args.cmd ?? args.command;
      return command ? [Array.isArray(command) ? command.join(' ') : String(command)] : [];
    } catch {
      return [];
    }
  }
  return [];
}

function outputText(payload) {
  const output = payload.output;
  if (typeof output === 'string') return output;
  if (Array.isArray(output)) return output.map((part) => part.text ?? '').join('\n');
  return '';
}

function codexError(text) {
  const exit = text.match(/exit_code\\?"\s*:\s*([1-9]\d*)/);
  if (!exit) return null;
  const body = text.split('Output:\n')[1] ?? text;
  const first = body.split('\n').find((line) => line.trim()) ?? `exit ${exit[1]}`;
  return `exit ${exit[1]}: ${first}`;
}

function readCodex(file, session) {
  for (const { line, record } of records(file)) {
    const loc = `${file}:${line}`;
    seeTime(session, record.timestamp);
    const payload = record.payload ?? {};
    if (record.type === 'turn_context' && payload.model) session.models.add(payload.model);
    if (record.type === 'event_msg' && payload.type === 'token_count' && payload.info?.total_token_usage) {
      session.turns += 1;
      session.first_loc ??= loc;
      session.context_tokens = payload.info.total_token_usage.input_tokens ?? 0;
      session.output_tokens = payload.info.total_token_usage.output_tokens ?? 0;
    }
    if (record.type !== 'response_item') continue;
    if (payload.type === 'custom_tool_call' || payload.type === 'function_call') {
      increment(session.tool_calls, payload.name ?? payload.type);
      for (const command of commandsFromCall(payload)) seeCommand(session, command, loc);
    }
    if (payload.type === 'custom_tool_call_output' || payload.type === 'function_call_output') {
      const text = outputText(payload);
      const error = codexError(text);
      seeResult(session, error ?? text, loc, error !== null);
    }
  }
}

function codexSessions(id, codexDir, root) {
  const heads = [];
  for (const file of walk(codexDir)) {
    const entries = parseLines(head(file, CODEX_HEAD_BYTES), { partialTail: true });
    const meta = entries.find(({ record }) => record.type === 'session_meta')?.record.payload ?? {};
    if (!meta.cwd || !(meta.cwd === root || meta.cwd.startsWith(`${root}/`))) continue;
    const parent = meta.source?.subagent?.thread_spawn?.parent_thread_id ?? meta.parent_thread_id ?? null;
    heads.push({ file, id: meta.id ?? meta.session_id, parent, role: codexRole(userTexts(entries), id) });
  }
  // Subagents join through their parent thread, transitively.
  const members = new Map(heads.filter((entry) => entry.role).map((entry) => [entry.id, entry]));
  let grew = true;
  while (grew) {
    grew = false;
    for (const entry of heads) {
      if (members.has(entry.id) || !members.has(entry.parent)) continue;
      members.set(entry.id, { ...entry, role: 'codex: subagent' });
      grew = true;
    }
  }
  const sessions = [];
  for (const entry of members.values()) {
    const session = emptySession('codex', entry.file);
    session.role = entry.role;
    session.unavailable = CODEX_UNAVAILABLE;
    readCodex(entry.file, session);
    sessions.push(session);
  }
  return sessions.sort((a, b) => (a.start ?? '').localeCompare(b.start ?? ''));
}

// --- digest ----------------------------------------------------------------

function modelMismatch(session) {
  if (session.unavailable.includes('model_expectation')) return null;
  const expected = session.requested_model ?? session.definition_model;
  if (!expected || session.models.size === 0) return false;
  return [...session.models].some((model) => !model.includes(expected));
}

function finish(session, cap) {
  const minutes = session.start && session.end ? Math.round((Date.parse(session.end) - Date.parse(session.start)) / 60_000) : null;
  const unavailable = new Set(session.unavailable);
  return {
    source: session.source,
    file: session.file,
    first_loc: session.first_loc,
    role: session.role,
    ...(session.description ? { description: session.description } : {}),
    ...(session.source === 'claude' && session.role !== 'orchestrator'
      ? { definition_model: session.definition_model ?? null, requested_model: session.requested_model ?? null }
      : {}),
    models: [...session.models].sort(),
    model_mismatch: modelMismatch(session),
    start: session.start,
    end: session.end,
    wall_minutes: minutes,
    turns: session.turns,
    context_tokens: session.context_tokens,
    output_tokens: session.output_tokens,
    advisor_calls: unavailable.has('advisor_calls') ? null : session.advisor_calls,
    tool_calls: top(session.tool_calls, cap.families),
    bash_families: top(session.bash_families, cap.families),
    prefix_boilerplate: session.prefix_boilerplate,
    wait_loops: session.wait_loops,
    wait_loc: session.wait_loc,
    repeated_commands: ranked(session.commands, 3, cap.repeated, 'command'),
    rereads: unavailable.has('rereads') ? null : ranked(session.reads, 2, cap.rereads, 'path'),
    errors: session.errors.slice(0, cap.errors),
    error_count: session.error_count,
    hook_blocks: unavailable.has('hook_blocks') ? null : ranked(session.hooks, 1, cap.families, 'hook'),
    large_results: session.large_results.slice(0, cap.large),
    spills: session.spills,
    unavailable: [...unavailable],
  };
}

// Counts merged over the feature's sessions; a command run once in each of three sessions recurs.
function recurring(sessions, cap) {
  const commands = {};
  const sequences = {};
  for (const session of sessions) {
    for (const [command, value] of Object.entries(session.commands)) {
      commands[command] ??= { count: 0, sessions: 0, loc: value.loc };
      commands[command].count += value.count;
      commands[command].sessions += 1;
    }
    for (let i = 0; i + 3 <= session.sequence.length; i += 1) {
      const key = session.sequence.slice(i, i + 3).map((step) => step.family).join(' → ');
      tally(sequences, key, session.sequence[i].loc);
    }
  }
  return {
    commands: ranked(commands, 2, cap.recurring, 'command'),
    sequences: ranked(sequences, 2, cap.sequences, 'sequence'),
  };
}

// A digest that would pass the cap keeps fewer list entries, then none, and says so.
function build(id, sessions, preserved) {
  const make = (cap, dropLists) => {
    const finished = sessions.map((session) => finish(session, cap));
    if (dropLists) {
      for (const session of finished) {
        for (const key of ['errors', 'large_results', 'repeated_commands']) session[key] = [];
        for (const key of ['rereads', 'hook_blocks']) if (session[key]) session[key] = [];
        session.bash_families = top(session.bash_families, 5);
        session.tool_calls = top(session.tool_calls, 5);
      }
    }
    const all = [...finished, ...preserved];
    const sum = (key) => all.reduce((total, session) => total + (session[key] ?? 0), 0);
    return {
      feature: id,
      generated_at: new Date().toISOString(),
      incomplete: [],
      sessions: all,
      recurring: recurring(sessions, cap),
      totals: {
        sessions: all.length,
        turns: sum('turns'),
        context_tokens: sum('context_tokens'),
        output_tokens: sum('output_tokens'),
        prefix_boilerplate: sum('prefix_boilerplate'),
        wait_loops: sum('wait_loops'),
        errors: sum('error_count'),
      },
    };
  };
  let result = make(CAP, false);
  if (preserved.length > 0) result.incomplete.push(`${preserved.length} sessions kept from an earlier digest: their transcripts are gone`);
  const fits = (value) => Buffer.byteLength(`${JSON.stringify(value, null, 1)}\n`) <= DIGEST_CAP_BYTES;
  if (!fits(result)) {
    const notes = result.incomplete;
    result = make(SHRUNK, false);
    result.incomplete = [...notes, `lists shortened to fit the ${DIGEST_CAP_BYTES}-byte cap`];
  }
  if (!fits(result)) {
    const notes = result.incomplete;
    result = make(SHRUNK, true);
    result.incomplete = [...notes, `per-session lists dropped to fit the ${DIGEST_CAP_BYTES}-byte cap`];
  }
  return { result, fits: fits(result) };
}

function digestFile(outDir, id) {
  return join(outDir, `${id.toLowerCase().replace('.', '-')}.json`);
}

function digest(options) {
  const id = options.positional[1];
  if (!id || !FEATURE.test(id)) fail('digest needs a feature ID like T33.F02');
  const root = mainCheckout(options.root ?? process.cwd());
  const claudeDir = options['claude-dir'] ?? join(homedir(), '.claude', 'projects', root.replace(/[^A-Za-z0-9]/g, '-'));
  const codexDir = options['codex-dir'] ?? join(homedir(), '.codex', 'sessions');
  const agentsDir = options['agents-dir'] ?? join(root, '.claude', 'agents');
  const outDir = options.out ?? join(root, '.bench-artifacts', 'retro');

  const sessions = [...claudeSessions(id, claudeDir, agentsDir), ...codexSessions(id, codexDir, root)];
  if (sessions.length === 0) fail(`no session names ${id} (Claude goal sessions in ${claudeDir}, Codex sessions in ${codexDir})`);

  // A refresh never loses evidence: sessions an earlier digest recorded whose transcripts are gone stay.
  const file = digestFile(outDir, id);
  const seen = new Set(sessions.map((session) => session.file));
  const previous = existsSync(file) ? JSON.parse(readFileSync(file, 'utf8')).sessions ?? [] : [];
  const preserved = previous.filter((session) => !seen.has(session.file) && !existsSync(session.file)).map((session) => ({ ...session, preserved: true }));

  const { result, fits } = build(id, sessions, preserved);
  const text = `${JSON.stringify(result, null, 1)}\n`;
  if (!fits) fail(`${id} digest is ${Buffer.byteLength(text)} bytes even with its lists dropped, over the ${DIGEST_CAP_BYTES}-byte cap; nothing written`);
  mkdirSync(outDir, { recursive: true });
  writeFileSync(file, text);
  const t = result.totals;
  const incomplete = result.incomplete.length > 0 ? `; incomplete: ${result.incomplete.join('; ')}` : '';
  process.stdout.write(
    `${file}: ${t.sessions} sessions, ${t.turns} turns, ${(t.context_tokens / 1e6).toFixed(1)}M context tokens, ${t.prefix_boilerplate} prefixed commands, ${t.wait_loops} wait loops, ${t.errors} tool errors, ${Buffer.byteLength(text)} bytes${incomplete}\n`,
  );
}

// --- due -------------------------------------------------------------------

function uncovered(root) {
  const added = git(root, 'log', 'main', '--diff-filter=A', '--format=%H', '--', RETROS).split('\n').filter(Boolean);
  if (added.length === 0) return null;
  const baseline = added.at(-1);
  const covered = new Set();
  const dir = join(root, RETROS);
  for (const name of existsSync(dir) ? readdirSync(dir) : []) {
    const match = readFileSync(join(dir, name), 'utf8').match(/^Covers:\s*(.+)$/m);
    for (const id of match ? match[1].split(/[\s,]+/) : []) if (FEATURE.test(id)) covered.add(id);
  }
  const ids = [];
  for (const subject of git(root, 'log', '--reverse', '--format=%s', `${baseline}..main`).split('\n')) {
    const match = subject.match(CLOSURE);
    if (match && !covered.has(match[1]) && !ids.includes(match[1])) ids.push(match[1]);
  }
  return ids;
}

function due(options) {
  const root = options.root ?? process.cwd();
  const threshold = Number(options.threshold ?? DEFAULT_THRESHOLD);
  const ids = uncovered(root);
  if (ids === null) {
    process.stdout.write(`retro not due: no retro baseline (nothing committed under ${RETROS}/)\n`);
    return;
  }
  const list = ids.length > 0 ? ` (${ids.join(', ')})` : '';
  process.stdout.write(
    ids.length >= threshold
      ? `retro due: ${ids.length} features since the last retro${list}\n`
      : `retro not due: ${ids.length} of ${threshold} features${list}\n`,
  );
}

// --- aggregate -------------------------------------------------------------

const mtok = (n) => (n / 1e6).toFixed(1);
const ktok = (n) => (n / 1e3).toFixed(0);
const na = (value) => (value === null || value === undefined ? 'n/a' : value);

function cell(text) {
  return `\`${String(text).replace(/\|/g, '\\|').replace(/`/g, "'")}\``;
}

function aggregate(options) {
  const root = options.root ?? process.cwd();
  const ids = options.positional.length > 1 ? options.positional.slice(1) : uncovered(root) ?? [];
  const dir = options.digests ?? join(mainCheckout(root), '.bench-artifacts', 'retro');
  const digests = [];
  const missing = [];
  for (const id of ids) {
    const file = digestFile(dir, id);
    if (existsSync(file)) digests.push(JSON.parse(readFileSync(file, 'utf8')));
    else missing.push(id);
  }
  const out = ['# Retro aggregate', '', `Features: ${ids.join(', ') || 'none'}`, `Missing digests: ${missing.join(', ') || 'none'}`];
  for (const d of digests) for (const note of d.incomplete ?? []) out.push(`Incomplete: ${d.feature}: ${note}`);
  out.push('', '`n/a`: the source records no such signal (Codex: re-reads, hook blocks, advisor calls, expected model).', '');

  out.push('## Sessions', '', '| feature | role | models | turns | context Mtok | output ktok | tool calls | prefixed | wait loops | errors | hook blocks | minutes | first record |', '| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |');
  const roles = {};
  const commands = {};
  const sequences = {};
  const errors = {};
  const hooks = {};
  const waits = [];
  const mismatches = [];
  const rereads = [];
  for (const d of digests) {
    for (const s of d.sessions) {
      const calls = Object.values(s.tool_calls).reduce((sum, n) => sum + n, 0);
      const blocks = s.hook_blocks === null ? null : s.hook_blocks.reduce((sum, h) => sum + h.count, 0);
      out.push(`| ${d.feature} | ${s.role}${s.preserved ? ' (kept)' : ''} | ${s.models.join(', ')} | ${s.turns} | ${mtok(s.context_tokens)} | ${ktok(s.output_tokens)} | ${calls} | ${s.prefix_boilerplate} | ${s.wait_loops} | ${s.error_count} | ${na(blocks)} | ${na(s.wall_minutes)} | ${na(s.first_loc)} |`);
      roles[s.role] ??= { sessions: 0, turns: 0, context: 0, output: 0, calls: 0 };
      const role = roles[s.role];
      role.sessions += 1;
      role.turns += s.turns;
      role.context += s.context_tokens;
      role.output += s.output_tokens;
      role.calls += calls;
      for (const e of s.errors) {
        const key = e.text.replace(/\d+/g, 'N').slice(0, 100);
        errors[key] ??= { count: 0, loc: e.loc };
        errors[key].count += 1;
      }
      for (const h of s.hook_blocks ?? []) {
        hooks[h.hook] ??= { count: 0, loc: h.loc };
        hooks[h.hook].count += h.count;
      }
      if (s.wait_loops > 0) waits.push(`- ${d.feature} ${s.role}: ${s.wait_loops} (first: ${s.wait_loc})`);
      if (s.model_mismatch) mismatches.push(`- ${d.feature} ${s.role}: expected ${s.requested_model ?? s.definition_model}, ran ${s.models.join(', ')} (${s.first_loc})`);
      for (const r of s.rereads ?? []) rereads.push(`- ${d.feature} ${s.role}: ${r.count}× ${r.path} (first: ${r.loc})`);
    }
    // One counting path: each digest's merged command and sequence counts, summed across features.
    for (const r of d.recurring.commands) {
      commands[r.command] ??= { count: 0, sessions: 0, features: new Set(), loc: r.loc };
      commands[r.command].count += r.count;
      commands[r.command].sessions += r.sessions;
      commands[r.command].features.add(d.feature);
    }
    for (const r of d.recurring.sequences) {
      sequences[r.sequence] ??= { count: 0, features: new Set(), loc: r.loc };
      sequences[r.sequence].count += r.count;
      sequences[r.sequence].features.add(d.feature);
    }
  }
  out.push('', '## Totals by role', '', '| role | sessions | turns | context Mtok | output ktok | tool calls |', '| --- | --- | --- | --- | --- | --- |');
  for (const [role, r] of Object.entries(roles).sort((a, b) => b[1].context - a[1].context)) {
    out.push(`| ${role} | ${r.sessions} | ${r.turns} | ${mtok(r.context)} | ${ktok(r.output)} | ${r.calls} |`);
  }
  out.push('', '## Recurring commands (3 or more runs over the covered features)', '', '| command | runs | sessions | features | first |', '| --- | --- | --- | --- | --- |');
  for (const [command, v] of Object.entries(commands).filter(([, v]) => v.count >= 3).sort((a, b) => b[1].count - a[1].count).slice(0, 30)) {
    out.push(`| ${cell(command)} | ${v.count} | ${v.sessions} | ${[...v.features].join(', ')} | ${v.loc} |`);
  }
  out.push('', '## Recurring command sequences', '');
  for (const [sequence, v] of Object.entries(sequences).filter(([, v]) => v.count >= 3).sort((a, b) => b[1].count - a[1].count).slice(0, 15)) {
    out.push(`- ${v.count}× ${sequence} (${[...v.features].join(', ')}; first: ${v.loc})`);
  }
  out.push('', '## Polling loops', '', ...(waits.length ? waits : ['- none']));
  out.push('', '## Model mismatches', '', ...(mismatches.length ? mismatches : ['- none among sessions with an expected model']));
  out.push('', '## Hook blocks', '');
  for (const [hook, v] of Object.entries(hooks).sort((a, b) => b[1].count - a[1].count)) out.push(`- ${v.count}× ${hook} (first: ${v.loc})`);
  out.push('', '## Tool errors (first line, grouped)', '');
  for (const [text, v] of Object.entries(errors).sort((a, b) => b[1].count - a[1].count).slice(0, 25)) out.push(`- ${v.count}× ${text} (first: ${v.loc})`);
  out.push('', '## Re-reads', '', ...(rereads.length ? rereads.slice(0, 25) : ['- none']), '');
  process.stdout.write(out.join('\n'));
}

// --- show ------------------------------------------------------------------

function clip(text, limit = 300) {
  const flat = String(text ?? '').replace(/\s+/g, ' ').trim();
  return flat.length > limit ? `${flat.slice(0, limit)}…` : flat;
}

function summarize(record) {
  const payload = record.payload ?? {};
  if (record.type === 'assistant') {
    return (record.message?.content ?? [])
      .map((block) => {
        if (block.type === 'tool_use') return `${block.name}: ${clip(block.input?.command ?? block.input?.file_path ?? JSON.stringify(block.input))}`;
        if (block.type === 'text') return `text: ${clip(block.text, 200)}`;
        if (block.type === 'server_tool_use') return block.name;
        return null;
      })
      .filter(Boolean)
      .join(' | ');
  }
  if (record.type === 'user') {
    if (typeof record.message?.content === 'string') return `prompt: ${clip(record.message.content, 200)}`;
    return (record.message?.content ?? [])
      .filter((block) => block.type === 'tool_result')
      .map((block) => `${block.is_error ? 'ERROR: ' : ''}${clip(resultText(block.content))}`)
      .join(' | ');
  }
  if (record.attachment) return `${record.attachment.type} ${clip(record.attachment.hookName ?? '')} ${clip(record.attachment.blockingError?.blockingError ?? '', 200)}`.trim();
  if (record.type === 'response_item') {
    if (payload.type === 'message') return `${payload.role}: ${clip((payload.content ?? []).map((part) => part.text ?? '').join(' '), 200)}`;
    if (payload.type?.endsWith('_output')) return clip(outputText(payload));
    return `${payload.name ?? ''} ${clip(payload.input ?? payload.arguments ?? '')}`.trim();
  }
  return clip(payload.type ?? record.subtype ?? '', 100);
}

function kind(record) {
  if (record.type === 'user' && Array.isArray(record.message?.content) && record.message.content.some((block) => block.type === 'tool_result')) return 'tool_result';
  if (record.attachment) return 'attachment';
  if (record.type === 'response_item' || record.type === 'event_msg') return record.payload?.type ?? record.type;
  return record.type;
}

function show(options) {
  const loc = options.positional[1] ?? '';
  const match = loc.match(/^(.*):(\d+)$/);
  if (!match || !existsSync(match[1])) fail('show needs <transcript.jsonl>:<line>');
  const center = Number(match[2]);
  const around = Number(options.around ?? 3);
  const out = [];
  for (const { line, record } of records(match[1])) {
    if (line < center - around || line > center + around) continue;
    const summary = summarize(record);
    if (summary) out.push(`${line} ${kind(record)} ${summary}`);
  }
  process.stdout.write(`${out.join('\n')}\n`);
}

const options = parseArgs(process.argv.slice(2));
const command = options.positional[0];
if (command === 'digest') digest(options);
else if (command === 'due') due(options);
else if (command === 'aggregate') aggregate(options);
else if (command === 'show') show(options);
else fail('usage: retro-digest.mjs digest <TNN.FNN> | due [--threshold N] | aggregate [IDs...] | show <file:line> [--around N]');
