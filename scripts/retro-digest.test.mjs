import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';

const script = join(process.cwd(), 'scripts', 'retro-digest.mjs');

function dir(prefix) {
  return realpathSync(mkdtempSync(join(tmpdir(), `petri-retro-${prefix}.`)));
}

function write(file, content) {
  mkdirSync(file.slice(0, file.lastIndexOf('/')), { recursive: true });
  writeFileSync(file, content);
}

function jsonl(records) {
  return `${records.map((record) => JSON.stringify(record)).join('\n')}\n`;
}

function run(args, cwd = process.cwd()) {
  return spawnSync(process.execPath, [script, ...args], { cwd, encoding: 'utf8' });
}

function git(root, ...args) {
  const result = spawnSync('git', args, { cwd: root, encoding: 'utf8' });
  assert.equal(result.status, 0, result.stderr);
  return result.stdout.trim();
}

function repo() {
  const root = dir('repo');
  git(root, 'init', '-q', '-b', 'main');
  git(root, 'config', 'user.email', 'test@example.invalid');
  git(root, 'config', 'user.name', 'Test');
  const commit = (subject, file, content = subject) => {
    write(join(root, file), content);
    git(root, 'add', '.');
    git(root, 'commit', '-q', '-m', subject);
  };
  commit('init', 'init.md');
  return { root, commit };
}

let clock = 0;
function assistant(id, content, { model = 'claude-opus-5-5', usage } = {}) {
  clock += 60_000;
  return {
    type: 'assistant',
    timestamp: new Date(Date.UTC(2026, 10, 4) + clock).toISOString(),
    message: {
      id,
      model,
      content,
      usage: usage ?? { input_tokens: 10, cache_creation_input_tokens: 100, cache_read_input_tokens: 890, output_tokens: 50 },
    },
  };
}

function bash(id, command) {
  return { type: 'tool_use', id, name: 'Bash', input: { command } };
}

function result(id, content, isError = false) {
  return { type: 'user', message: { content: [{ type: 'tool_result', tool_use_id: id, content, is_error: isError }] } };
}

function claudeFixture() {
  const projects = dir('claude');
  const agents = dir('agents');
  write(join(agents, 'roadmap-benchmark-specialist.md'), '---\nname: roadmap-benchmark-specialist\nmodel: sonnet\n---\nBody\n');
  write(
    join(projects, 'sess-1.jsonl'),
    jsonl([
      { type: 'user', message: { content: '<pasted_content id="x">\n/goal Roadmap feature T99.F01 is complete on main.\n</pasted_content>' } },
      assistant('m1', [
        bash('t1', 'export PATH="$HOME/bin:$PATH"; cd /repo && git log --oneline -3'),
        { type: 'tool_use', id: 't2', name: 'Agent', input: { subagent_type: 'roadmap-benchmark-specialist', model: 'haiku', description: 'T99.F01 goal' } },
      ]),
      // Split entry of the same API response: usage must not be counted twice.
      assistant('m1', [{ type: 'text', text: 'more' }]),
      result('t1', 'abc'),
      assistant('m2', [bash('t3', 'until grep -q done log; do sleep 5; done')]),
      result('t3', 'fatal: no such file\nmore', true),
      assistant('m3', [{ type: 'tool_use', id: 't4', name: 'Read', input: { file_path: '/repo/a.rs' } }]),
      assistant('m4', [{ type: 'tool_use', id: 't5', name: 'Read', input: { file_path: '/repo/a.rs' } }, bash('t7', 'git status')]),
      assistant('m5', [
        { type: 'server_tool_use', id: 's1', name: 'advisor', input: {} },
        bash('t6', 'for i in $(seq 1 5); do grep -q done log && break; sleep 5; done'),
      ]),
      assistant('m6', [
        { type: 'tool_use', id: 't8', name: 'SendMessage', input: { to: 'b1', summary: 'Requirement question', message: 'long' } },
        { type: 'tool_use', id: 't9', name: 'AskUserQuestion', input: { questions: [{ question: 'Stop the live server?' }] } },
        bash('t10', 'sed -n 1,80p docs/workflow.md'),
        { type: 'tool_use', id: 't11', name: 'Read', input: { file_path: '/repo/AGENTS.md' } },
        { type: 'tool_use', id: 't12', name: 'Skill', input: { skill: 'rust-skills' } },
        bash('t13', "sed -i '' s/a/b/ notes.md"),
      ]),
      result('t9', 'Your questions have been answered: "Stop the live server?"="Stop it for me".'),
      { type: 'user', message: { content: 'Another Claude session sent a message:\n<agent-message from="b1">\n[Subagent hand-back] Frame text. The report follows:\n  Goal profile done.\n  More detail.' } },
      { type: 'user', message: { content: 'please also check canyon' } },
    ]),
  );
  // A discussion session that only prints the goal command must not match.
  write(
    join(projects, 'sess-2.jsonl'),
    jsonl([
      { type: 'user', message: { content: 'give me the goal command' } },
      assistant('z1', [{ type: 'text', text: '/goal Roadmap feature T99.F01 is complete on main.' }]),
    ]),
  );
  const sub = join(projects, 'sess-1', 'subagents');
  write(join(sub, 'agent-b1.meta.json'), JSON.stringify({ agentType: 'roadmap-benchmark-specialist', description: 'T99.F01 goal', toolUseId: 't2' }));
  write(
    join(sub, 'agent-b1.jsonl'),
    jsonl([
      assistant('b1', [bash('u1', 'PATH=/x:$PATH make bench PROFILE=goal')], { model: 'claude-sonnet-5-5' }),
      assistant('b2', [bash('u2', 'PATH=/x:$PATH make bench PROFILE=goal')], { model: 'claude-sonnet-5-5' }),
      assistant('b3', [bash('u3', 'PATH=/x:$PATH make bench PROFILE=goal'), bash('u4', 'git status'), { type: 'tool_use', id: 'u5', name: 'Edit', input: { file_path: '/repo/b.md' } }], { model: 'claude-sonnet-5-5' }),
      { type: 'attachment', attachment: { type: 'hook_blocking_error', hookName: 'PostToolUse:Edit', blockingError: { blockingError: '[command hook]: implementer-compile-check: failed' } } },
    ]),
  );
  return { projects, agents, sub };
}

function rollout(meta, briefs, body = []) {
  return jsonl([
    { type: 'session_meta', timestamp: '2026-11-04T10:00:00.000Z', payload: meta },
    { type: 'turn_context', payload: { model: 'gpt-6.1-sol' } },
    { type: 'response_item', payload: { type: 'message', role: 'user', content: [{ type: 'input_text', text: '# AGENTS.md instructions for /repo\nT99.F01' }] } },
    ...briefs.map((text) => ({ type: 'response_item', payload: { type: 'message', role: 'user', content: [{ type: 'input_text', text }] } })),
    ...body,
  ]);
}

function codexFixture(root) {
  const codex = dir('codex');
  const day = join(codex, '2026', '11', '04');
  write(
    join(day, 'rollout-lens.jsonl'),
    rollout({ id: 'lens', cwd: root }, ['This brief is fixed text.\n\n# Final diff review, lens 1 (correctness): T99.F01\n'], [
      { type: 'response_item', timestamp: '2026-11-04T10:01:00.000Z', payload: { type: 'custom_tool_call', name: 'exec', input: 'await tools.exec_command({cmd:"git status",max_output_tokens:1})' } },
      { type: 'response_item', payload: { type: 'custom_tool_call', name: 'exec', input: 'await tools.exec_command({cmd:"cat /home/u/.agents/skills/adversarial-code-review/SKILL.md"})' } },
      { type: 'response_item', payload: { type: 'custom_tool_call_output', output: [{ type: 'input_text', text: 'Script completed\nOutput:\n' }, { type: 'input_text', text: '{"exit_code":2,"output":"x"}' }] } },
      { type: 'event_msg', timestamp: '2026-11-04T10:05:00.000Z', payload: { type: 'token_count', info: { total_token_usage: { input_tokens: 5000, output_tokens: 300 } } } },
    ]),
  );
  // An old goal session is still the feature's: membership is identity, not a date window.
  write(join(codex, '2026', '09', '01', 'rollout-goal.jsonl'), rollout({ id: 'goal', cwd: `${root}/.worktrees/t99-f01` }, ['Set a goal: roadmap feature T99.F01 is complete on main.']));
  write(join(day, 'rollout-child.jsonl'), rollout({ id: 'child', cwd: root, source: { subagent: { thread_spawn: { parent_thread_id: 'goal' } } } }, ['Implement the build pass.']));
  // A mention is not membership; another checkout is not this repository.
  write(join(day, 'rollout-mention.jsonl'), rollout({ id: 'mention', cwd: root }, ['# Final diff review, lens 1 (correctness): T98.F01\n\nDepends on T99.F01.']));
  write(join(day, 'rollout-elsewhere.jsonl'), rollout({ id: 'elsewhere', cwd: '/other/repo' }, ['# Final diff review, lens 1 (correctness): T99.F01']));
  return codex;
}

function digestArgs(id, { root, projects, agents, codex, out }) {
  return ['digest', id, '--root', root, '--claude-dir', projects, '--codex-dir', codex, '--agents-dir', agents, '--out', out];
}

test('digest attributes sessions, dedupes split usage, and flags the patterns a retro reads', () => {
  const { root } = repo();
  const { projects, agents } = claudeFixture();
  const codex = codexFixture(root);
  const out = dir('out');
  const proc = run(digestArgs('T99.F01', { root, projects, agents, codex, out }));
  assert.equal(proc.status, 0, proc.stderr);
  const digest = JSON.parse(readFileSync(join(out, 't99-f01.json'), 'utf8'));
  assert.equal(digest.feature, 'T99.F01');
  assert.deepEqual(digest.incomplete, []);
  assert.deepEqual(
    digest.sessions.map((session) => session.role),
    ['orchestrator', 'roadmap-benchmark-specialist', 'codex: orchestrator', 'codex: Final diff review, lens 1 (correctness)', 'codex: subagent'],
  );

  const [orchestrator, specialist, , lens] = digest.sessions;
  assert.equal(orchestrator.turns, 6);
  assert.equal(orchestrator.context_tokens, 6000);
  assert.equal(orchestrator.output_tokens, 300);
  // An in-place shell edit is the first edit: twelve calls came before it.
  assert.equal(orchestrator.calls_before_first_edit, 12);
  assert.deepEqual(
    orchestrator.steering_refs.map(({ path, count }) => [path, count]),
    [['AGENTS.md', 1], ['docs/workflow.md', 1], ['skill:rust-skills', 1]],
  );
  assert.match(orchestrator.steering_refs[1].loc, /sess-1\.jsonl:10$/);
  assert.deepEqual(
    orchestrator.events.map(({ kind, text }) => [kind, text]),
    [
      ['spawn', 'roadmap-benchmark-specialist (model haiku): T99.F01 goal'],
      ['message', 'to roadmap-benchmark-specialist: Requirement question'],
      ['ask', 'Stop the live server?'],
      ['answer', 'Your questions have been answered: "Stop the live server?"="Stop it for me".'],
      ['handback', 'from roadmap-benchmark-specialist: Goal profile done.'],
      ['user', 'please also check canyon'],
    ],
  );
  assert.match(orchestrator.events[2].loc, /sess-1\.jsonl:10$/);
  assert.equal(orchestrator.events_omitted, 0);
  assert.equal(orchestrator.advisor_calls, 1);
  assert.equal(orchestrator.prefix_boilerplate, 1);
  assert.equal(orchestrator.wait_loops, 2);
  assert.match(orchestrator.wait_loc, /sess-1\.jsonl:5$/);
  assert.equal(orchestrator.bash_families['git log'], 1);
  assert.deepEqual(orchestrator.rereads.map(({ path, count }) => ({ path, count })), [{ path: '/repo/a.rs', count: 2 }]);
  assert.match(orchestrator.rereads[0].loc, /sess-1\.jsonl:7$/);
  assert.equal(orchestrator.errors[0].text, 'fatal: no such file');
  assert.match(orchestrator.errors[0].loc, /sess-1\.jsonl:6$/);
  assert.equal(orchestrator.model_mismatch, false);

  assert.equal(specialist.definition_model, 'sonnet');
  assert.equal(specialist.requested_model, 'haiku');
  assert.deepEqual(specialist.models, ['claude-sonnet-5-5']);
  assert.equal(specialist.model_mismatch, true);
  assert.equal(specialist.prefix_boilerplate, 3);
  assert.deepEqual(specialist.repeated_commands.map(({ command, count }) => ({ command, count })), [{ command: 'make bench PROFILE=goal', count: 3 }]);
  assert.deepEqual(specialist.hook_blocks.map(({ hook, count }) => ({ hook, count })), [{ hook: 'PostToolUse:Edit', count: 1 }]);
  assert.equal(specialist.calls_before_first_edit, 4);

  assert.equal(lens.source, 'codex');
  assert.deepEqual(lens.models, ['gpt-6.1-sol']);
  assert.equal(lens.context_tokens, 5000);
  assert.equal(lens.error_count, 1);
  assert.deepEqual(lens.steering_refs.map(({ path, count }) => [path, count]), [['skills/adversarial-code-review/SKILL.md', 1]]);
  assert.equal(lens.events, null);
  assert.match(lens.errors[0].text, /^exit 2: /);
  // Signals Codex does not record are unavailable, never a measured zero.
  assert.equal(lens.rereads, null);
  assert.equal(lens.hook_blocks, null);
  assert.equal(lens.advisor_calls, null);
  assert.equal(lens.model_mismatch, null);

  const status = digest.recurring.commands.find((entry) => entry.command === 'git status');
  assert.deepEqual({ count: status.count, sessions: status.sessions }, { count: 3, sessions: 3 });
  assert.equal(digest.totals.sessions, 5);
});

test('a refresh keeps sessions whose transcripts are gone and marks the digest incomplete', () => {
  const { root } = repo();
  const { projects, agents, sub } = claudeFixture();
  const paths = { root, projects, agents, codex: dir('empty'), out: dir('out') };
  assert.equal(run(digestArgs('T99.F01', paths)).status, 0);
  rmSync(join(sub, 'agent-b1.jsonl'));
  const proc = run(digestArgs('T99.F01', paths));
  assert.equal(proc.status, 0, proc.stderr);
  const digest = JSON.parse(readFileSync(join(paths.out, 't99-f01.json'), 'utf8'));
  assert.deepEqual(digest.sessions.map((session) => [session.role, session.preserved === true]), [['orchestrator', false], ['roadmap-benchmark-specialist', true]]);
  assert.match(digest.incomplete.join(' '), /1 sessions kept from an earlier digest/);
});

test('a digest over the byte cap shortens its lists and says so', () => {
  const { root } = repo();
  const { projects, agents, sub } = claudeFixture();
  for (let n = 0; n < 30; n += 1) {
    const lines = [];
    for (let e = 0; e < 25; e += 1) {
      lines.push(assistant(`x${n}-${e}`, [bash(`x${n}-${e}`, `cmd-${n}-${e}`)]));
      lines.push(result(`x${n}-${e}`, `error ${e} ${'y'.repeat(190)}`, true));
    }
    write(join(sub, `agent-x${n}.jsonl`), jsonl(lines));
  }
  const out = dir('out');
  const proc = run(digestArgs('T99.F01', { root, projects, agents, codex: dir('empty'), out }));
  assert.equal(proc.status, 0, proc.stderr);
  const file = join(out, 't99-f01.json');
  assert.ok(statSync(file).size <= 128 * 1024, `digest is ${statSync(file).size} bytes`);
  const digest = JSON.parse(readFileSync(file, 'utf8'));
  assert.match(digest.incomplete.join(' '), /byte cap/);
  assert.equal(digest.sessions.length, 32);
  assert.equal(digest.totals.errors, 30 * 25 + 1);
});

test('a refresh keeps the timeline of an orchestrator whose transcript is gone', () => {
  const { root } = repo();
  const { projects, agents } = claudeFixture();
  const codex = codexFixture(root);
  const paths = { root, projects, agents, codex, out: dir('out') };
  assert.equal(run(digestArgs('T99.F01', paths)).status, 0);
  rmSync(join(projects, 'sess-1.jsonl'));
  const proc = run(digestArgs('T99.F01', paths));
  assert.equal(proc.status, 0, proc.stderr);
  const digest = JSON.parse(readFileSync(join(paths.out, 't99-f01.json'), 'utf8'));
  const kept = digest.sessions.find((session) => session.role === 'orchestrator');
  assert.equal(kept.preserved, true);
  assert.equal(kept.events.length, 6);
});

test('a timeline past the event cap is marked incomplete with the omitted count', () => {
  const { root } = repo();
  const projects = dir('claude');
  const asks = Array.from({ length: 85 }, (_, n) => ({ type: 'tool_use', id: `q${n}`, name: 'AskUserQuestion', input: { questions: [{ question: `Q${n}?` }] } }));
  write(join(projects, 'sess.jsonl'), jsonl([{ type: 'user', message: { content: '/goal Roadmap feature T99.F01 is complete on main.' } }, assistant('a1', asks)]));
  const out = dir('out');
  const proc = run(digestArgs('T99.F01', { root, projects, agents: dir('agents'), codex: dir('empty'), out }));
  assert.equal(proc.status, 0, proc.stderr);
  const digest = JSON.parse(readFileSync(join(out, 't99-f01.json'), 'utf8'));
  assert.equal(digest.sessions[0].events.length, 80);
  assert.match(digest.incomplete.join(' '), /^5 timeline events omitted/);
});

test('show --full prints the whole selected record', () => {
  const projects = dir('claude');
  const brief = `Build the feature. ${'detail '.repeat(200)}END`;
  write(join(projects, 'sess.jsonl'), jsonl([assistant('a1', [{ type: 'tool_use', id: 'g1', name: 'Agent', input: { description: 'build', prompt: brief } }])]));
  const proc = run(['show', `${join(projects, 'sess.jsonl')}:1`, '--full']);
  assert.equal(proc.status, 0, proc.stderr);
  assert.match(proc.stdout, /^1 assistant\n\[Agent\]\n/);
  assert.ok(proc.stdout.includes(brief), 'the brief is printed whole');
});

test('show prints one compact line per record around a locator', () => {
  const { projects } = claudeFixture();
  const proc = run(['show', `${join(projects, 'sess-1.jsonl')}:6`, '--around', '1']);
  assert.equal(proc.status, 0, proc.stderr);
  const out = proc.stdout.trim().split('\n');
  assert.equal(out.length, 3);
  assert.match(out[0], /^5 assistant Bash: until grep -q done log/);
  assert.match(out[1], /^6 tool_result ERROR: fatal: no such file/);
  assert.match(out[2], /^7 assistant Read: \/repo\/a\.rs/);
});

test('digest fails when no session names the feature', () => {
  const { root } = repo();
  const { projects, agents } = claudeFixture();
  const proc = run(digestArgs('T97.F01', { root, projects, agents, codex: codexFixture(root), out: dir('out') }));
  assert.notEqual(proc.status, 0);
  assert.match(proc.stderr, /no session/);
});

test('due counts distinct closures after the retro baseline that no record covers', () => {
  const { root, commit } = repo();
  commit('docs(t01-f01): close T01.F01; before the baseline', 'a.md');
  let proc = run(['due', '--root', root]);
  assert.equal(proc.status, 0, proc.stderr);
  assert.match(proc.stdout, /no retro baseline/);

  commit('docs(retro): baseline', 'docs/progress/retros/README.md');
  commit('docs(t02-f01): close T02.F01', 'b.md');
  commit("docs(t02-f01): close T02.F01 on main's tree", 'c.md');
  commit('docs(t03-f01): close T03.F01', 'd.md');
  proc = run(['due', '--root', root, '--threshold', '2']);
  assert.match(proc.stdout, /^retro due: 2 features since the last retro \(T02\.F01, T03\.F01\)/);

  commit('docs(retro): first retro', 'docs/progress/retros/2026-11-05.md', '# Retro\n\nCovers: T02.F01\n');
  proc = run(['due', '--root', root, '--threshold', '2']);
  assert.match(proc.stdout, /^retro not due: 1 of 2 features \(T03\.F01\)/);
});

test('aggregate merges uncovered digests, keeps cross-session repeats, and names features without one', () => {
  const { root, commit } = repo();
  commit('docs(retro): baseline', 'docs/progress/retros/README.md');
  commit('docs(t99-f01): close T99.F01', 'docs/specs/roadmap/t99-f01-thing.md', '# Spec\n\n## Notes for AI Agents\n\n- Cost: lens1 1 P1,\n  lens2 0.\n- Decision: other.\n');
  commit('docs(t98-f01): close T98.F01', 'c.md');
  commit('fix(t99-f01): repair the closure regression', 'AGENTS.md', '# Rules\n\none\n');
  const { projects, agents } = claudeFixture();
  const out = join(root, '.bench-artifacts', 'retro');
  const made = run(digestArgs('T99.F01', { root, projects, agents, codex: codexFixture(root), out }));
  assert.equal(made.status, 0, made.stderr);
  const proc = run(['aggregate', '--root', root, '--skills-dir', dir('skills')]);
  assert.equal(proc.status, 0, proc.stderr);
  assert.match(proc.stdout, /Features: T99\.F01, T98\.F01/);
  assert.match(proc.stdout, /- T99\.F01 ask: Stop the live server\? \(\S+sess-1\.jsonl:10\)/);
  assert.match(proc.stdout, /- T99\.F01: \w+ fix\(t99-f01\): repair the closure regression/);
  assert.match(proc.stdout, /- T99\.F01: Cost: lens1 1 P1, lens2 0\./);
  assert.doesNotMatch(proc.stdout, /Decision: other/);
  assert.match(proc.stdout, /\| AGENTS\.md \| 3 \| \d+ \| every Claude and Codex session \| 1 \| \S+sess-1\.jsonl:10 \|/);
  assert.match(proc.stdout, /- T99\.F01 codex: orchestrator: timeline not extracted/);
  assert.match(proc.stdout, /Missing digests: T98\.F01/);
  assert.match(proc.stdout, /\| roadmap-benchmark-specialist \|/);
  assert.match(proc.stdout, /\| `make bench PROFILE=goal` \| 3 \| 1 \| T99\.F01 \| \S+agent-b1\.jsonl:1 \|/);
  // Run once in each of three sessions: it recurs although no session repeats it.
  assert.match(proc.stdout, /\| `git status` \| 3 \| 3 \| T99\.F01 \|/);
  assert.match(proc.stdout, /roadmap-benchmark-specialist: expected haiku, ran claude-sonnet-5-5/);
  assert.match(proc.stdout, /codex: Final diff review, lens 1 \(correctness\) \| gpt-6\.1-sol \| 1 \| 0\.0 \| 0 \| 2 \| 0 \| 0 \| 1 \| n\/a \|/);
});
