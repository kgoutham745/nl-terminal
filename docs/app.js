const SCENARIOS = {
  files: [
    '<span class="t-blue">[powershell]</span> <span class="t-dim">D:\\projects\\nl-terminal&gt;</span> <span class="t-mag">show me all files</span>',
    '<span class="t-mag-b">❯ [Natural Language]</span> <span class="t-mag">show me all files</span>',
    '<span class="t-cyan-b">▶ [Command]         </span> <span class="t-cyan-b">Get-ChildItem</span>',
    '  <span class="t-dim">Summary:</span> <span class="t-cyan">Lists all files and directories in the current directory.</span>',
    '<span class="t-green-b">┌─ [Command Output] ───────────────────────────────────────────</span>',
    '<span class="t-green">Mode                 LastWriteTime         Length Name</span>',
    '<span class="t-green">----                 -------------         ------ ----</span>',
    '<span class="t-green">d-----        30-11-2026  02:55 PM                src</span>',
    '<span class="t-green">-a----        30-11-2026  02:54 PM          11357 LICENSE</span>',
    '<span class="t-green">-a----        30-11-2026  02:54 PM            492 Cargo.toml</span>',
    '<span class="t-green">-a----        30-11-2026  02:54 PM           3412 README.md</span>',
    '<span class="t-green">└─ [Exit 0] ───────────────────────────────────────────────────</span>'
  ].join('\n'),

  safety: [
    '<span class="t-blue">[powershell]</span> <span class="t-dim">D:\\projects\\nl-terminal&gt;</span> <span class="t-mag">delete the temp build folder</span>',
    '<span class="t-mag-b">❯ [Natural Language]</span> <span class="t-mag">delete the temp build folder</span>',
    '<span class="t-cyan-b">▶ [Command]         </span> <span class="t-cyan-b">Remove-Item -Recurse -Force .\\temp</span>',
    '  <span class="t-dim">Summary:</span> <span class="t-cyan">Recursively removes the temp directory and its contents.</span>',
    '',
    '<span class="t-yellow-b">⚠ DESTRUCTIVE COMMAND DETECTED</span>',
    '  • Deletes files or directories',
    'Are you sure you want to execute this command? [y/N]: <span class="t-yellow-b">n</span>',
    '<span class="t-yellow">Execution cancelled.</span>'
  ].join('\n'),

  error: [
    '<span class="t-blue">[powershell]</span> <span class="t-dim">D:\\projects\\app&gt;</span> <span class="t-mag">run the local deploy script</span>',
    '<span class="t-mag-b">❯ [Natural Language]</span> <span class="t-mag">run the local deploy script</span>',
    '<span class="t-cyan-b">▶ [Command]         </span> <span class="t-cyan-b">.\\deploy.ps1</span>',
    '<span class="t-green-b">┌─ [Command Output] ───────────────────────────────────────────</span>',
    '<span class="t-red-b">File D:\\projects\\app\\deploy.ps1 cannot be loaded because running scripts is disabled on this system.</span>',
    '<span class="t-red-b">└─ [Exit 1] ──────────────────────────────────────────────────</span>',
    '<span class="t-red-b">✗</span> Command failed with exit code 1',
    '',
    '<span class="t-yellow-b">▲ [Error Analysis] ────────────────────────────────────────────</span>',
    '  <span class="t-red-b">Cause      :</span> <span class="t-yellow">PowerShell Execution Policy blocked running the script.</span>',
    '  <span class="t-yellow-b">Suggestions:</span>',
    '    <span class="t-yellow-b">1.</span> <span class="t-yellow">Allow local/signed scripts for the current user without admin rights.</span>',
    '    <span class="t-yellow-b">2.</span> <span class="t-yellow">Or run the script with -ExecutionPolicy Bypass.</span>',
    '  <span class="t-green-b">Suggested fix:</span> <span class="t-cyan-b">Set-ExecutionPolicy -Scope CurrentUser -ExecutionPolicy RemoteSigned</span>',
    'Run suggested fix? [y/N]: '
  ].join('\n'),

  linux: [
    '<span class="t-blue">[bash]</span> <span class="t-dim">/home/dev/workspace&gt;</span> <span class="t-mag">find the 5 largest files here</span>',
    '<span class="t-mag-b">❯ [Natural Language]</span> <span class="t-mag">find the 5 largest files here</span>',
    '<span class="t-cyan-b">▶ [Command]         </span> <span class="t-cyan-b">du -ah . | sort -rh | head -n 5</span>',
    '  <span class="t-dim">Summary:</span> <span class="t-cyan">Lists the five largest files or directories by size.</span>',
    '<span class="t-green-b">┌─ [Command Output] ───────────────────────────────────────────</span>',
    '<span class="t-green">42M     ./target/release/nlterm</span>',
    '<span class="t-green">14M     ./target/release/deps</span>',
    '<span class="t-green">6.2M    ./Cargo.lock</span>',
    '<span class="t-green">1.1M    ./src</span>',
    '<span class="t-green">12K     ./LICENSE</span>',
    '<span class="t-green">└─ [Exit 0] ───────────────────────────────────────────────────</span>'
  ].join('\n')
};

const demoEl = document.getElementById('terminal-demo');
const tabButtons = document.querySelectorAll('.tab-btn');

function renderScenario(key) {
  if (!demoEl || !SCENARIOS[key]) return;
  demoEl.innerHTML = SCENARIOS[key];
  tabButtons.forEach((btn) => {
    const active = btn.dataset.scenario === key;
    btn.classList.toggle('active', active);
    btn.setAttribute('aria-selected', String(active));
  });
}

tabButtons.forEach((btn) => {
  btn.addEventListener('click', () => renderScenario(btn.dataset.scenario));
});

renderScenario('files');

document.querySelectorAll('.copy-btn').forEach((btn) => {
  btn.addEventListener('click', async () => {
    const text = btn.getAttribute('data-copy') || '';
    try {
      await navigator.clipboard.writeText(text);
      const orig = btn.textContent;
      btn.textContent = 'Copied!';
      setTimeout(() => {
        btn.textContent = orig;
      }, 1400);
    } catch {
      btn.textContent = 'Select & Ctrl+C';
    }
  });
});
