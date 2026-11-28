<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue';
import { t, localeRef, setLocale, supportedLocales } from './i18n.ts';
import { createHostAdapter } from './host/adapter.ts';
import { connect, connectionState, errorMessage, status, refresh, dispose } from './store.ts';
import SignPanel from './components/SignPanel.vue';
import HBuilderXPanel from './components/HBuilderXPanel.vue';
import CertPanel from './components/CertPanel.vue';
import AccountPanel from './components/AccountPanel.vue';
import SettingsPanel from './components/SettingsPanel.vue';

const tab = ref<'sign' | 'hbx' | 'certs' | 'accounts' | 'settings'>('sign');

function onLocaleChange(event: Event): void {
  setLocale((event.target as HTMLSelectElement).value);
}

onMounted(async () => {
  await connect(createHostAdapter());
  await refresh();
});
onUnmounted(dispose);
</script>

<template>
  <div class="app-shell">
    <header class="topbar">
      <div class="brand">
        <span class="logo">🔏</span>
        <div>
          <strong>{{ t('app.title') }}</strong>
          <small>{{ t('app.subtitle') }}</small>
        </div>
      </div>
      <div class="topbar-right">
        <select :value="localeRef" @change="onLocaleChange">
          <option v-for="item in supportedLocales" :key="item" :value="item">{{ item }}</option>
        </select>
        <span class="chip" :class="connectionState">
          {{ connectionState === 'ready' ? t('status.ready') : connectionState === 'starting' ? t('status.starting') : t('status.unavailable') }}
        </span>
      </div>
    </header>

    <nav class="tabs">
      <button v-for="item in ['sign', 'hbx', 'certs', 'accounts', 'settings'] as const" :key="item"
        :class="{ active: tab === item }" @click="tab = item">
        {{ t(`tabs.${item}`) }}
      </button>
    </nav>

    <main v-if="connectionState === 'ready'" class="content">
      <SignPanel v-if="tab === 'sign'" />
      <HBuilderXPanel v-else-if="tab === 'hbx'" />
      <CertPanel v-else-if="tab === 'certs'" />
      <AccountPanel v-else-if="tab === 'accounts'" />
      <SettingsPanel v-else />
    </main>
    <main v-else class="content empty-state">
      <p>{{ t('status.unavailable') }}</p>
      <p class="muted">{{ errorMessage }}</p>
    </main>

    <footer class="statusbar">
      <span v-if="status">v{{ status.version }} · zsign {{ status.zsignAvailable ? '✓' : '✗' }} · {{ status.certCount }} {{ t('tabs.certs') }} · {{ status.accountCount }} {{ t('tabs.accounts') }}</span>
    </footer>
  </div>
</template>

