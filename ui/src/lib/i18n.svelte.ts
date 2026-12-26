export const en = {
  'app.tagline': 'Build a real 3D game, no code needed',
  'app.subtitle': 'Place platforms, add behaviors, press Play.',
  'app.loading': 'Opening workspace…',
  'app.offlineCore': 'Core service is not reachable. Start the Triadia app again.',
  'app.retry': 'Try again',
  'common.fa': 'فارسی',
  'common.en': 'English',
  'common.language': 'Language',
  'common.theme': 'Theme',
  'common.light': 'Light',
  'common.dark': 'Dark',
  'common.close': 'Close',
  'common.cancel': 'Cancel',
  'common.logs': 'Logs',
  'common.logsEmpty': 'No log lines yet.',
  'common.refresh': 'Refresh',
  'boot.step.dirs': 'Workspace folders are ready',
  'boot.step.core': 'Rust core answered',
  'boot.step.pins': 'Engine pin: Godot 4.8-stable',
  'creator.label': 'Made by Amin',
  'creator.title': 'About the maker',
  'creator.body': 'Triadia is being built by Amin as a 3D game maker that stays light on weak computers and works in Persian and English from day one.',
  'creator.nameNote': 'The name Triadia is tentative for now.',
  'brand.tentative': 'working name',
  'diff.demoOpen': 'Try a preview change',
  'diff.title': 'Change preview',
  'diff.subtitle': 'Nothing is saved until you press Apply.',
  'diff.added': 'Added',
  'diff.removed': 'Removed',
  'diff.fields': 'Field changes',
  'diff.before': 'Before',
  'diff.after': 'After',
  'diff.apply': 'Apply change',
  'diff.undo': 'Undo',
  'diff.committed': 'Applied. You can undo it from here.',
  'diff.undone': 'Undone — the project is back to its earlier state.',
  'diff.working': 'Preparing the preview…',
  'diff.error': 'Could not prepare the change.',
  'diff.close': 'Close',
  'diff.redo': 'Redo',
  'diff.redone': 'Redone.',
  'diff.audit': 'Recorded in the audit log',
  'diff.warnings': 'Things to check',
} as const;

export const fa: Record<keyof typeof en, string> = {
  'app.tagline': 'بازی سه‌بعدی واقعی بساز، بدون اینکه کد بنویسی',
  'app.subtitle': 'سکو بذار، رفتار اضافه کن، بعد بزن بازی کن.',
  'app.loading': 'دارم فضای کار رو باز می‌کنم…',
  'app.offlineCore': 'هستهٔ برنامه جواب نمی‌ده. Triadia رو دوباره باز کن.',
  'app.retry': 'یه بار دیگه امتحان کن',
  'common.fa': 'فارسی',
  'common.en': 'English',
  'common.language': 'زبان',
  'common.theme': 'پوسته',
  'common.light': 'روشن',
  'common.dark': 'تیره',
  'common.close': 'بستن',
  'common.cancel': 'نه، بی‌خیال',
  'common.logs': 'گزارش‌ها',
  'common.logsEmpty': 'هنوز خطی در گزارش‌ها نیست.',
  'common.refresh': 'تازه‌سازی',
  'boot.step.dirs': 'پوشه‌های فضای کار آماده‌ست',
  'boot.step.core': 'هستهٔ Rust جواب داد',
  'boot.step.pins': 'موتور: Godot 4.8-stable',
  'creator.label': 'ساختهٔ امین',
  'creator.title': 'دربارهٔ سازنده',
  'creator.body': 'Triadia رو امین می‌سازه؛ یک بازی‌ساز سه‌بعدی که روی سیستم‌های ضعیف هم سبک می‌مونه و از روز اول فارسی و انگلیسی رو جدی می‌گیره.',
  'creator.nameNote': 'اسم Triadia فعلاً موقته.',
  'brand.tentative': 'اسم موقت',
  'diff.demoOpen': 'یه تغییر رو با پیش‌نمایش امتحان کن',
  'diff.title': 'پیش‌نمایش تغییر',
  'diff.subtitle': 'تا زدن دکمهٔ اعمال، چیزی ذخیره نمی‌شه.',
  'diff.added': 'اضافه می‌شه',
  'diff.removed': 'حذف می‌شه',
  'diff.fields': 'تغییر فیلدها',
  'diff.before': 'قبل',
  'diff.after': 'بعد',
  'diff.apply': 'اعمال تغییر',
  'diff.undo': 'برگردون',
  'diff.committed': 'اعمال شد. از همین‌جا می‌تونی برش گردونی.',
  'diff.undone': 'برگشت — پروژه دقیقاً به حالت قبل برگشت.',
  'diff.working': 'دارم پیش‌نمایش رو آماده می‌کنم…',
  'diff.error': 'آماده کردن تغییر نشد.',
  'diff.close': 'بستن',
  'diff.redo': 'دوباره انجام بده',
  'diff.redone': 'دوباره انجام شد.',
  'diff.audit': 'در گزارش ممیزی ثبت شد',
  'diff.warnings': 'چند نکته برای بررسی',
};

export type Locale = 'fa' | 'en';
export type TextKey = keyof typeof en;

const dicts: Record<Locale, Record<TextKey, string>> = { fa, en };

let current = $state<Locale>('fa');

export const i18n = {
  get locale(): Locale {
    return current;
  },
  set locale(value: Locale) {
    current = value;
  },
  dir(): 'rtl' | 'ltr' {
    return current === 'fa' ? 'rtl' : 'ltr';
  },
  t(key: TextKey, params?: Record<string, string | number>): string {
    let value: string = dicts[current][key] ?? dicts.en[key] ?? key;
    if (params) {
      for (const [name, replacement] of Object.entries(params)) {
        value = value.replaceAll(`{${name}}`, String(replacement));
      }
    }
    return value;
  },
  keys(): TextKey[] {
    return Object.keys(en) as TextKey[];
  }
};

export function missingKeys(): string[] {
  const enKeys = new Set(Object.keys(en));
  const faKeys = new Set(Object.keys(fa));
  const missing: string[] = [];
  for (const key of enKeys) if (!faKeys.has(key)) missing.push(`fa:${key}`);
  for (const key of faKeys) if (!enKeys.has(key)) missing.push(`en:${key}`);
  return missing;
}

export function faDigits(input: string | number): string {
  if (current !== 'fa') return String(input);
  return String(input).replace(/[0-9]/g, (d) => '۰۱۲۳۴۵۶۷۸۹'[Number(d)]);
}
