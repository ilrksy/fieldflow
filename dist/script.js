const form = document.querySelector('#report-form');
const status = document.querySelector('#status');
const report = document.querySelector('#report');
const download = document.querySelector('#download');
const submit = form.querySelector('button');

form.addEventListener('submit', async (event) => {
  event.preventDefault();
  submit.disabled = true;
  report.hidden = true;
  download.hidden = true;
  status.textContent = 'Preparing draft…';
  try {
    const response = await fetch('/api/report', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(Object.fromEntries(new FormData(form))),
    });
    if (response.status === 400) {
      status.textContent = 'Enter a project name and describe the completed work.';
      return;
    }
    if (!response.ok) throw new Error('Report request failed');
    report.textContent = (await response.json()).report;
    report.hidden = false;
    download.hidden = false;
    status.textContent = 'Draft ready for review.';
  } catch {
    status.textContent = 'The report service is unavailable. Please try again.';
  } finally {
    submit.disabled = false;
  }
});

download.addEventListener('click', () => {
  const url = URL.createObjectURL(new Blob([report.textContent], { type: 'text/plain' }));
  const link = document.createElement('a');
  link.href = url;
  link.download = 'fieldflow-site-report.txt';
  link.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
});
