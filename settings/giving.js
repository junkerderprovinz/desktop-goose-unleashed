export const COFFEE = 'https://buymeacoffee.com/widget/page/junkerderprovinz?description=&color=%23FFDD00';
export const PAYPAL = 'https://www.paypal.com/donate/?hosted_button_id=76FVV52TKXTUS';

// One address for every chain that runs Ethereum's machine: the same key opens it on all of them.
const EVM = '0xFF6726C5bd76C8FD6b6bE7Ea5CEd4621fde5e841';
const bitcoin = { id: 'bitcoin', name: 'Bitcoin', address: 'bc1q078lt57t4n5zq5md3knz3ythum0w78zmjw5eda' };
const lightning = { id: 'lightning', name: 'Lightning', address: 'junkerderprovinz@cake.cash' };
const ethereum = { id: 'ethereum', name: 'Ethereum', address: EVM };
const base = { id: 'base', name: 'Base', address: EVM };
const optimism = { id: 'optimism', name: 'Optimism', address: EVM };
const bsc = { id: 'bsc', name: 'BNB Smart Chain', address: EVM };
const solana = { id: 'solana', name: 'Solana', address: 'GrTyhSbZVArdaZAr3TqWDrkEGahomLtNZJ41qPLm3dHd' };
const sui = { id: 'sui', name: 'Sui', address: '0xa76677f71d107c9a957c2d1814b68027cbd4ad9dbf28d911a97fad5d2fc3a414' };
const xrpl = { id: 'xrpl', name: 'XRP Ledger', address: 'rwMK2nXqChT4JYWVypMypnpctDcM9jgWmG', untagged: true };

export const COINS = [
  { id: 'btc', symbol: 'BTC', name: 'Bitcoin', networks: [bitcoin, lightning] },
  { id: 'eth', symbol: 'ETH', name: 'Ethereum', networks: [ethereum, base, optimism] },
  { id: 'usdt', symbol: 'USDT', name: 'Tether', networks: [ethereum, bsc, solana] },
  { id: 'usdc', symbol: 'USDC', name: 'USD Coin', networks: [ethereum, base, solana] },
  { id: 'bnb', symbol: 'BNB', name: 'BNB', networks: [bsc] },
  { id: 'sol', symbol: 'SOL', name: 'Solana', networks: [solana] },
  { id: 'sui', symbol: 'SUI', name: 'Sui', networks: [sui] },
  { id: 'xrp', symbol: 'XRP', name: 'XRP', networks: [xrpl] },
];
