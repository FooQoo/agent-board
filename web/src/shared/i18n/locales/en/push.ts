// The notifications row of the phone settings.
export const pushEn = {
  push: {
    title: 'Notifications',
    offBody: 'Get a notification on this phone when the board has something for you.',
    onBody: 'Notifications are on for this phone.',
    deniedBody:
      'Notifications are blocked for this phone. The board works without them. To allow them, open Settings, choose Remote Agent Project, and turn on Notifications.',
    needsDeviceBody:
      'This phone is not registered yet. Enter the passcode from the PC again to register it, then turn on notifications.',
    unsupportedIos:
      'On iPhone, notifications need the Home Screen app. Tap Share, choose Add to Home Screen, then open Remote Agent Project from the Home Screen.',
    unsupported: 'This browser cannot receive notifications.',
    enable: 'Enable notifications',
    disable: 'Turn off',
    failed: 'Could not change the notification setting. Try again.',
  },
  pushPrompt: {
    title: 'Turn on notifications?',
    body: 'Get a notification on this phone when a result is ready, even while the app is closed.',
    note: 'You can choose what to be notified about, or turn it off, in Settings.',
    later: 'Not now',
  },
};
