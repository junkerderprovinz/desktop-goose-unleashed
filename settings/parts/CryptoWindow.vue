<script setup>
import { computed, ref, shallowRef } from 'vue';
import { copyText } from '@glimstone/core';
import { CRYPTO_MARKS } from '@glimstone/core/cryptoMarks';
import { CryptoDonateDialog } from '@glimstone/vue';
import { COINS } from '../giving.js';
import { t } from '../text.js';
import Giving from './Giving.vue';

const noted = (network) => ({ ...network, note: network.untagged && t().give.untagged });
const coins = COINS.map(({ networks, ...coin }) => {
  const { tile, ink } = CRYPTO_MARKS[coin.id];
  return { ...coin, networks: networks.map(noted), tile: { color: tile, ink } };
});

const coin = shallowRef(coins[0]);
const network = shallowRef(coins[0].networks[0]);
const copied = ref(false);

function pick(nextCoin, nextNetwork) {
  coin.value = nextCoin;
  network.value = nextNetwork;
  copied.value = false;
}
async function copy(_, { address }) {
  copied.value = await copyText(address);
  setTimeout(() => (copied.value = false), 1500);
}

const text = computed(() => ({ ...t().give.crypto, copyLabel: copied.value ? t().copied : t().copy, closeLabel: t().window.close }));
</script>

<template>
  <Giving :window="CryptoDonateDialog" :coins="coins" :coin="coin" :network="network" :text="text" @pick="pick" @copy="copy" />
</template>
