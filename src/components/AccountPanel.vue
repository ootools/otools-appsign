<script setup lang="ts">
import { ref } from 'vue';
import { t } from '../i18n.ts';
import { accounts, client, refresh } from '../store.ts';
import { isValidAppleId, stateKey } from '../domain/accounts.ts';

const appleId = ref('');
const password = ref('');
const label = ref('');
const code = ref('');
const detail = ref('');
const error = ref('');

async function add(): Promise<void> {
  if (!isValidAppleId(appleId.value) || !password.value) {
    error.value = t('accounts.invalid');
    return;
  }
  error.value = '';
  try {
    await client.value?.addAccount({ apple_id: appleId.value, password: password.value, label: label.value });
    appleId.value = '';
    password.value = '';
    label.value = '';
    await refresh();
  } catch (cause) {
    error.value = cause instanceof Error ? cause.message : String(cause);
  }
}

async function validate(id: string): Promise<void> {
  error.value = '';
  detail.value = '';
  try {
    const result = await client.value?.validateAccount(id, code.value.trim() || undefined);
    if (result) {
      detail.value = `${t(stateKey(result.state))}${result.detail ? ` — ${result.detail}` : ''}`;
    }
  } catch (cause) {
    error.value = cause instanceof Error ? cause.message : String(cause);
  }
}

async function remove(id: string): Promise<void> {
  if (!window.confirm(t('common.delete'))) return;
  await client.value?.deleteAccount(id);
  await refresh();
}
</script>

<template>
  <section class="panel">
    <div class="panel-head"><h2>{{ t('accounts.title') }}</h2></div>
    <p class="notice">{{ t('accounts.experimental') }}</p>

    <div class="import-form">
      <div class="grid">
        <div class="field"><label>{{ t('accounts.appleId') }}</label><input v-model="appleId" type="email" autocomplete="off" /></div>
        <div class="field"><label>{{ t('accounts.label') }}</label><input v-model="label" /></div>
      </div>
      <div class="field"><label>{{ t('accounts.password') }}</label><input v-model="password" type="password" autocomplete="off" /></div>
      <button class="primary" @click="add">{{ t('accounts.add') }}</button>
      <span v-if="error" class="error">{{ error }}</span>
    </div>

    <p v-if="!accounts.length" class="muted">{{ t('accounts.empty') }}</p>
    <ul v-else class="card-list">
      <li v-for="account in accounts" :key="account.id" class="card">
        <div class="card-main">
          <strong>{{ account.label || account.apple_id }}</strong>
          <span class="muted">{{ account.apple_id }}</span>
          <span class="badge">{{ t(stateKey(account.state)) }}</span>
        </div>
        <div class="row compact">
          <input v-model="code" class="code-input" :placeholder="t('accounts.code')" />
          <button size="small" @click="validate(account.id)">{{ t('accounts.validate') }}</button>
          <button size="small" @click="remove(account.id)">{{ t('common.delete') }}</button>
        </div>
      </li>
    </ul>
    <p v-if="detail" class="notice">{{ detail }}</p>
  </section>
</template>
