const ACCENTS = ['#5b8cff', '#8b5cf6', '#22c55e', '#f59e0b', '#ef4444'];

function stored(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

export function installPluginTheme(): void {
  const host = (window as unknown as { __OTOOLS_THEME__?: { mode?: string; accent?: string } }).__OTOOLS_THEME__;
  const mode = host?.mode ?? stored('otools:theme-mode') ?? (matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light');
  const root = document.documentElement;
  root.classList.toggle('dark', mode === 'dark');
  root.classList.toggle('light', mode !== 'dark');
  const accent = host?.accent ?? stored('otools:theme-accent') ?? ACCENTS[0];
  root.style.setProperty('--as-accent', accent);
  root.style.setProperty('--as-accent-soft', `${accent}22`);
  window.addEventListener('message', (event) => {
    const data = event.data as { type?: string; mode?: string; accent?: string } | null;
    if (data?.type !== 'otools:theme-sync') return;
    if (data.mode) {
      root.classList.toggle('dark', data.mode === 'dark');
      root.classList.toggle('light', data.mode !== 'dark');
    }
    if (data.accent) root.style.setProperty('--as-accent', data.accent);
  });
}
