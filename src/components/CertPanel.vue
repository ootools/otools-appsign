<script setup lang="ts">
import { ref } from 'vue';
import { t } from '../i18n.ts';
import { adapter, certs, client, refresh } from '../store.ts';
import { certLabel, expiryDays, expiringSoon } from '../domain/certs.ts';

const p12Path = ref('');
const provisionPath = ref('');
const password = ref('');
const label = ref('');
const error = ref('');
const busy = ref(false);

async function pickP12(): Promise<void> {
  const path = await adapter.value?.pickP12();
  if (path) p12Path.value = path;
}
async function pickProvision(): Promise<void> {
  const path = await adapter.value?.pickProvision();
  if (path) provisionPath.value = path;
}
async function importCert(): Promise<void> {
  if (!p12Path.value || !password.value) {
    error.value = t('certs.invalid');
    return;
  }
  busy.value = true;
  error.value = '';
  try {
    await client.value?.importCert({
      p12_path: p12Path.value,
      password: password.value,
      provision_path: provisionPath.value || undefined,
      label: label.value,
    });
    password.value = '';
    await refresh();
  } catch (cause) {
    error.value = cause instanceof Error ? cause.message : String(cause);
  } finally {
    busy.value = false;
  }
}
async function check(id: string): Promise<void> {
  try {
    const result = await client.value?.checkCert(id);
    error.value = result?.valid ? t('certs.ok') : t('certs.invalid');
  } catch (cause) {
    error.value = cause instanceof Error ? cause.message : String(cause);
  }
}
async function remove(id: string): Promise<void> {
  if (!window.confirm(t('certs.confirm'))) return;
  await client.value?.deleteCert(id);
  await refresh();
}
</script>

<template>
  <section class="panel">
    <div class="panel-head"><h2>{{ t('certs.title') }}</h2></div>

    <div class="import-form">
      <div class="field"><label>{{ t('certs.p12') }}</label><div class="row"><input v-model="p12Path" spellcheck="false" /><button size="small" @click="pickP12">{{ t('sign.browse') }}</button></div></div>
      <div class="field"><label>{{ t('certs.provision') }}</label><div class="row"><input v-model="provisionPath" spellcheck="false" /><button size="small" @click="pickProvision">{{ t('sign.browse') }}</button></div></div>
      <div class="grid">
        <div class="field"><label>{{ t('certs.password') }}</label><input v-model="password" type="password" autocomplete="off" /></div>
        <div class="field"><label>{{ t('certs.label') }}</label><input v-model="label" /></div>
      </div>
      <button class="primary" :disabled="busy" @click="importCert">{{ t('certs.import') }}</button>
      <span v-if="error" class="error">{{ error }}</span>
    </div>

    <p v-if="!certs.length" class="muted">{{ t('certs.empty') }}</p>
    <ul v-else class="card-list">
      <li v-for="cert in certs" :key="cert.id" class="card">
        <div class="card-main">
          <strong>{{ certLabel(cert) }}</strong>
          <span class="muted">{{ cert.cert_type || 'certificate' }} · {{ t('certs.team') }} {{ cert.team_id || '—' }}</span>
          <span class="muted">{{ t('certs.expiry') }}: {{ cert.expiry || '—' }}</span>
        </div>
        <span v-if="expiringSoon(expiryDays(cert))" class="badge warn">{{ expiryDays(cert) }}d</span>
        <div class="row compact">
          <button size="small" @click="check(cert.id)">{{ t('certs.check') }}</button>
          <button size="small" @click="remove(cert.id)">{{ t('certs.delete') }}</button>
        </div>
      </li>
    </ul>
  </section>
</template>
