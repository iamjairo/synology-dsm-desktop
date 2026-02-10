import { invoke } from '@tauri-apps/api/core';
import { load } from '@tauri-apps/plugin-store';

const STORE_KEY = 'nas_url';

let store: Awaited<ReturnType<typeof load>>;
let setupScreen: HTMLElement | null;
let setupForm: HTMLFormElement | null;
let nasUrlInput: HTMLInputElement | null;
let errorMessage: HTMLElement | null;

function showError(message: string) {
  console.error(message);
  if (errorMessage) {
    errorMessage.textContent = message;
    errorMessage.style.display = 'block';
  } else {
    alert(message);
  }
}

function hideError() {
  if (errorMessage) {
    errorMessage.style.display = 'none';
  }
}

function normalizeUrl(url: string): string {
  let normalized = url.trim();

  // Remove hash routing (e.g., #/signin, #/desktop)
  const hashIndex = normalized.indexOf('#');
  if (hashIndex !== -1) {
    normalized = normalized.substring(0, hashIndex);
  }

  // Add https:// if no protocol specified
  if (!normalized.startsWith('http://') && !normalized.startsWith('https://')) {
    normalized = `https://${normalized}`;
  }

  return normalized;
}

async function loadDSM(url: string) {
  try {
    const fullUrl = normalizeUrl(url);

    // Call Rust backend to create a new webview window
    await invoke('load_dsm', { url: fullUrl });
  } catch (error) {
    showError(`Failed to load DSM: ${error}`);
    throw error;
  }
}

async function handleSetup(e: Event) {
  e.preventDefault();

  if (!nasUrlInput) return;

  const url = nasUrlInput.value.trim();
  if (!url) {
    showError('Please enter a valid NAS address');
    return;
  }

  try {
    hideError();

    // Normalize URL before saving
    const normalizedUrl = normalizeUrl(url);

    // Save URL to store
    await store.set(STORE_KEY, normalizedUrl);
    await store.save();

    // Load DSM in new window
    await loadDSM(normalizedUrl);
  } catch (error) {
    showError(`Failed to save settings: ${error}`);
  }
}

async function checkStoredUrl() {
  try {
    const storedUrl = await store.get<string>(STORE_KEY);

    if (storedUrl) {
      // URL is stored, load DSM directly
      await loadDSM(storedUrl);
    } else {
      // No URL stored, show setup screen
      if (setupScreen) setupScreen.style.display = 'flex';
    }
  } catch (error) {
    showError(`Failed to load settings: ${error}`);
    if (setupScreen) setupScreen.style.display = 'flex';
  }
}

window.addEventListener('DOMContentLoaded', async () => {
  try {
    // Initialize store
    store = await load('settings.json', {
      autoSave: false,
      defaults: {
        [STORE_KEY]: null,
      },
    });

    setupScreen = document.querySelector('#setup-screen');
    setupForm = document.querySelector('#setup-form');
    nasUrlInput = document.querySelector('#nas-url-input');
    errorMessage = document.querySelector('#error-message');

    setupForm?.addEventListener('submit', handleSetup);

    // Check if URL is already stored
    await checkStoredUrl();
  } catch (error) {
    console.error('Failed to initialize app:', error);
    alert(`Failed to initialize app: ${error}`);
  }
});
