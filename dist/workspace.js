const dashboard = document.querySelector('#dashboard');
const feedback = document.querySelector('#feedback');
const login = document.querySelector('#login');
const signIn = document.querySelector('#sign-in');
const signOut = document.querySelector('#logout');
const projectSelect = document.querySelector('#report-project');
const reportForm = document.querySelector('#create-report');
let workspaceKey = sessionStorage.getItem('fieldflow.workspaceKey') || '';

function lock() {
  workspaceKey = '';
  sessionStorage.removeItem('fieldflow.workspaceKey');
  login.reset();
  dashboard.hidden = true;
  signIn.hidden = false;
  signOut.hidden = true;
  document.querySelector('#workspace-name').textContent = '';
  document.querySelector('#counts').textContent = '';
  document.querySelector('#project-list').replaceChildren();
  document.querySelector('#report-list').replaceChildren();
  projectSelect.replaceChildren();
  document.querySelector('#create-project').reset();
  reportForm.reset();
}

async function api(path = '', body) {
  const options = { headers: { Authorization: `Bearer ${workspaceKey}` }, cache: 'no-store' };
  if (body !== undefined) {
    options.method = 'POST';
    options.headers['Content-Type'] = 'application/json';
    options.body = JSON.stringify(body);
  }
  const response = await fetch(`/api/workspace${path}`, options);
  if (response.status === 401) lock();
  if (!response.ok) throw new Error(await response.text() || 'Workspace request failed.');
  return response.status === 200 ? response.json() : undefined;
}

function element(tag, text) {
  const item = document.createElement(tag);
  item.textContent = text;
  return item;
}

function action(label, run) {
  const button = element('button', label);
  button.type = 'button';
  button.className = 'button primary';
  button.addEventListener('click', () => perform(button, run));
  return button;
}

async function perform(button, run) {
  button.disabled = true;
  feedback.textContent = '';
  try { await run(); }
  catch (error) { feedback.textContent = error.message; }
  finally { button.disabled = false; }
}

function reportEntry(report) {
  const details = document.createElement('details');
  details.append(element('summary', `${report.project} · ${report.status} · ${report.created_at.slice(0, 10)}`));
  const text = `SITE REPORT · ${report.status.toUpperCase()}\n${report.project}\nRecorded ${report.created_at} UTC\n\nWORK COMPLETED\n${report.work}\n\nPOTENTIAL VARIATIONS\n${report.variations || 'None recorded.'}`;
  details.append(element('pre', text), action('Download report', () => {
    const url = URL.createObjectURL(new Blob([text], { type: 'text/plain' }));
    const link = document.createElement('a');
    link.href = url;
    link.download = `fieldflow-report-${report.id}.txt`;
    link.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  }));
  const next = { Draft: 'Reviewed', Reviewed: 'Submitted' }[report.status];
  if (next) details.append(action(`Mark as ${next.toLowerCase()}`, async () => {
    await api(`/reports/${report.id}/status`, { status: next });
    await load();
    feedback.textContent = `Report marked as ${next.toLowerCase()}.`;
  }));
  return details;
}

async function load() {
  const requestedKey = workspaceKey;
  const data = await api();
  if (workspaceKey !== requestedKey) return;
  document.querySelector('#workspace-name').textContent = data.name;
  document.querySelector('#counts').textContent = `${data.projects.length} projects · ${data.reports.length} site reports`;
  const selected = projectSelect.value;
  projectSelect.replaceChildren(...data.projects.map(project => new Option(project.name, project.id)));
  if (data.projects.some(project => String(project.id) === selected)) projectSelect.value = selected;
  document.querySelector('#project-list').replaceChildren(...data.projects.map(project => element('li', project.name)));
  document.querySelector('#report-list').replaceChildren(...(data.reports.length ? data.reports.map(reportEntry) : [element('p', 'No reports yet.')]));
  signOut.hidden = false;
  signIn.hidden = true;
  dashboard.hidden = false;
}

signOut.addEventListener('click', () => {
  lock();
  feedback.textContent = 'Signed out.';
  document.querySelector('#key').focus();
});

login.addEventListener('submit', event => {
  event.preventDefault();
  perform(event.submitter, async () => {
    workspaceKey = new FormData(login).get('key').trim();
    await load();
    sessionStorage.setItem('fieldflow.workspaceKey', workspaceKey);
    login.reset();
  });
});

for (const [form, path, message] of [
  [document.querySelector('#create-project'), '/projects', 'Project created.'],
  [reportForm, '/reports', 'Report draft saved.'],
]) {
  form.addEventListener('submit', event => {
    event.preventDefault();
    perform(event.submitter, async () => {
      const input = Object.fromEntries(new FormData(form));
      if (path === '/reports') {
        if (!input.project_id) throw new Error('Add a project before saving a report.');
        input.project_id = Number(input.project_id);
      }
      await api(path, input);
      form.reset();
      await load();
      feedback.textContent = message;
    });
  });
}

if (workspaceKey) load().catch(error => { feedback.textContent = error.message; });
