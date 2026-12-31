import type { CapacitorConfig } from '@capacitor/cli';

const config: CapacitorConfig = {
  appId: 'de.openpushup.app',
  appName: 'Open Push-Up',
  webDir: 'dist',
  backgroundColor: '#080a08',
  android: {
    allowMixedContent: false,
  },
  plugins: {
    LocalNotifications: {
      smallIcon: 'ic_stat_pushup',
      iconColor: '#C8F560',
    },
  },
};

export default config;
