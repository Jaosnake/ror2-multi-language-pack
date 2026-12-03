using System;
using System.Reflection;
using System.Collections;
using System.Collections.Generic;
using RoR2;
using RoR2.UI;
using TMPro;
using UnityEngine;
using UnityEngine.UI;
using UnityEngine.EventSystems;
using Object = UnityEngine.Object;

namespace R2API;

internal static class LanguagePauseMenu
{
    private const int FooterHeight = 38;
    private const string LegendName = "PELELanguageInputLegend";
    private const string LanguageTokenPrefix = "LANG_SEL_";
    private static bool _hooksActive;

    // Cache SetCurrentLanguage reflection once.
    private static MethodInfo _setCurrentLanguageMethod;

    internal static void Init()
    {
        if (_hooksActive) return;
        _hooksActive = true;

        _setCurrentLanguageMethod = typeof(Language).GetMethod("SetCurrentLanguage",
            BindingFlags.Static | BindingFlags.NonPublic | BindingFlags.Public);

        On.RoR2.UI.PauseScreenController.Awake += OnPauseAwake;
    }

    internal static void Cleanup()
    {
        if (!_hooksActive) return;
        _hooksActive = false;
        On.RoR2.UI.PauseScreenController.Awake -= OnPauseAwake;
    }

    private static void OnPauseAwake(On.RoR2.UI.PauseScreenController.orig_Awake orig, PauseScreenController self)
    {
        orig(self);
        try
        {
            RegisterUiTokens();

            var panel = self.mainPanel;
            if (panel == null || panel.childCount == 0) return;

            var firstButton = panel.GetChild(0).GetChild(1);
            if (firstButton == null) return;

            var newButton = Object.Instantiate(firstButton, panel.GetChild(0));
            newButton.name = "LanguageSwitcherButton";

            var ctrl = newButton.GetComponentInChildren<LanguageTextMeshController>();
            if (ctrl != null)
                ctrl.token = "PELE_LANGUAGE_BUTTON";

            var oldText = newButton.GetComponentInChildren<HGTextMeshProUGUI>();
            if (oldText != null)
                oldText.text = Language.GetString("PELE_LANGUAGE_BUTTON");

            var hgButton = newButton.GetComponent<HGButton>();
            hgButton.onClick = new Button.ButtonClickedEvent();
            hgButton.onClick.AddListener(ShowLanguageDialog);

            newButton.transform.SetAsLastSibling();
        }
        catch (Exception ex)
        {
            LanguagePlugin.Logger?.LogError("Falha no botao de idiomas: " + ex.Message);
        }
    }

    private static void RegisterUiTokens()
    {
        LanguageAPI.AddOrUpdateToken("PELE_LANGUAGE_BUTTON", "Language");
        LanguageAPI.AddOrUpdateToken("PELE_LANGUAGE_BUTTON", "Idioma", "pt-BR");
        LanguageAPI.AddOrUpdateToken("PELE_LANGUAGE_BUTTON", "Lingua", "la");
        LanguageAPI.AddOrUpdateToken("PELE_LANGUAGE_BUTTON", "Lingvo", "eo");
        LanguageAPI.AddOrUpdateToken("PELE_LANGUAGE_BUTTON", "Мова", "uk");
        LanguageAPI.AddOrUpdateToken("PELE_LANGUAGE_BUTTON", "Sprache", "de");
        LanguageAPI.AddOrUpdateToken("PELE_LANGUAGE_BUTTON", "Idioma", "es-ES");
        LanguageAPI.AddOrUpdateToken("PELE_LANGUAGE_BUTTON", "Idioma", "es-419");
        LanguageAPI.AddOrUpdateToken("PELE_LANGUAGE_BUTTON", "Langue", "fr");
        LanguageAPI.AddOrUpdateToken("PELE_LANGUAGE_BUTTON", "Lingua", "it");
        LanguageAPI.AddOrUpdateToken("PELE_LANGUAGE_BUTTON", "言語", "ja");
        LanguageAPI.AddOrUpdateToken("PELE_LANGUAGE_BUTTON", "언어", "ko");
        LanguageAPI.AddOrUpdateToken("PELE_LANGUAGE_BUTTON", "Язык", "ru");
        LanguageAPI.AddOrUpdateToken("PELE_LANGUAGE_BUTTON", "Dil", "tr");
        LanguageAPI.AddOrUpdateToken("PELE_LANGUAGE_BUTTON", "语言", "zh-CN");
        LanguageAPI.AddOrUpdateToken("PELE_LANGUAGE_BUTTON", "اللغة", "ar");
        LanguageAPI.AddOrUpdateToken("PELE_LANGUAGE_BUTTON", "भाषा", "hi");
        LanguageAPI.AddOrUpdateToken("PELE_LANGUAGE_BUTTON", "ภาษา", "th");

        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_TITLE", "Select Language");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_TITLE", "Selecionar idioma", "pt-BR");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_TITLE", "Elige linguam", "la");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_TITLE", "Elekti lingvon", "eo");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_TITLE", "Вибрати мову", "uk");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_TITLE", "اختيار اللغة", "ar");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_TITLE", "भाषा चुनें", "hi");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_TITLE", "เลือกภาษา", "th");

        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_DESC", "Choose a language below. The change applies immediately.");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_DESC", "Escolha um idioma abaixo. A troca é aplicada imediatamente.", "pt-BR");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_DESC", "Elige linguam infra. Mutatio statim fit.", "la");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_DESC", "Elektu lingvon sube. La sxangxo validas tuj.", "eo");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_DESC", "Оберіть мову нижче. Зміна застосовується одразу.", "uk");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_DESC", "اختر لغة من الأسفل. يُطبَّق التغيير فورًا.", "ar");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_DESC", "नीचे से कोई भाषा चुनें। बदलाव तुरंत लागू होता है।", "hi");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_DESC", "เลือกภาษาด้านล่าง การเปลี่ยนแปลงจะมีผลทันที", "th");

        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL", "Cancel");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL", "Cancelar", "pt-BR");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL", "Abrogare", "la");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL", "Nuligi", "eo");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL", "Скасувати", "uk");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL", "إلغاء", "ar");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL", "रद्द करें", "hi");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL", "ยกเลิก", "th");

        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_APPLY_HINT", "Apply");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_APPLY_HINT", "Aplicar", "pt-BR");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_APPLY_HINT", "Applicare", "la");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_APPLY_HINT", "Apliki", "eo");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_APPLY_HINT", "Застосувати", "uk");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_APPLY_HINT", "تطبيق", "ar");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_APPLY_HINT", "लागू करें", "hi");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_APPLY_HINT", "ใช้", "th");

        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL_HINT", "Cancel");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL_HINT", "Cancelar", "pt-BR");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL_HINT", "Abrogare", "la");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL_HINT", "Nuligi", "eo");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL_HINT", "Скасувати", "uk");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL_HINT", "إلغاء", "ar");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL_HINT", "रद्द करें", "hi");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL_HINT", "ยกเลิก", "th");

        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_MOUSE_APPLY_HINT", "Left click");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_MOUSE_APPLY_HINT", "Clique esquerdo", "pt-BR");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_MOUSE_APPLY_HINT", "Clic sinistro", "la");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_MOUSE_APPLY_HINT", "Maldekstra klako", "eo");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_MOUSE_APPLY_HINT", "Ліва кнопка", "uk");

        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_ESC_HINT", "Esc");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_ESC_HINT", "Esc", "pt-BR");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_ESC_HINT", "Esc", "la");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_ESC_HINT", "Esc", "eo");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_ESC_HINT", "Esc", "uk");

        // Idiomas adicionais: texto da janela de escolha de idioma (24 idiomas no total).
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_TITLE", "Sprache auswählen", "de");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_DESC", "Wähle unten eine Sprache aus. Die Änderung wird sofort wirksam.", "de");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL", "Abbrechen", "de");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_APPLY_HINT", "Übernehmen", "de");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL_HINT", "Abbrechen", "de");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_MOUSE_APPLY_HINT", "Linksklick", "de");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_TITLE", "Seleccionar idioma", "es-ES");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_DESC", "Elige un idioma a continuación. El cambio se aplica de inmediato.", "es-ES");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL", "Cancelar", "es-ES");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_APPLY_HINT", "Aplicar", "es-ES");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL_HINT", "Cancelar", "es-ES");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_MOUSE_APPLY_HINT", "Clic izquierdo", "es-ES");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_TITLE", "Seleccionar idioma", "es-419");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_DESC", "Elige un idioma abajo. El cambio se aplica de inmediato.", "es-419");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL", "Cancelar", "es-419");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_APPLY_HINT", "Aplicar", "es-419");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL_HINT", "Cancelar", "es-419");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_MOUSE_APPLY_HINT", "Clic izquierdo", "es-419");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_TITLE", "Sélectionner la langue", "FR");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_DESC", "Choisissez une langue ci-dessous. Le changement s'applique immédiatement.", "FR");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL", "Annuler", "FR");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_APPLY_HINT", "Appliquer", "FR");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL_HINT", "Annuler", "FR");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_MOUSE_APPLY_HINT", "Clic gauche", "FR");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_ESC_HINT", "Échap", "FR");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_TITLE", "Seleziona lingua", "IT");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_DESC", "Scegli una lingua qui sotto. La modifica viene applicata subito.", "IT");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL", "Annulla", "IT");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_APPLY_HINT", "Applica", "IT");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL_HINT", "Annulla", "IT");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_MOUSE_APPLY_HINT", "Clic sinistro", "IT");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_TITLE", "言語を選択", "ja");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_DESC", "下から言語を選択してください。変更は即座に適用されます。", "ja");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL", "キャンセル", "ja");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_APPLY_HINT", "適用", "ja");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL_HINT", "キャンセル", "ja");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_MOUSE_APPLY_HINT", "左クリック", "ja");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_TITLE", "언어 선택", "ko");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_DESC", "아래에서 언어를 선택하세요. 변경 사항은 즉시 적용됩니다.", "ko");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL", "취소", "ko");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_APPLY_HINT", "적용", "ko");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL_HINT", "취소", "ko");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_MOUSE_APPLY_HINT", "좌클릭", "ko");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_TITLE", "Выбор языка", "RU");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_DESC", "Выберите язык ниже. Изменение вступает в силу сразу.", "RU");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL", "Отмена", "RU");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_APPLY_HINT", "Применить", "RU");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL_HINT", "Отмена", "RU");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_MOUSE_APPLY_HINT", "Левая кнопка", "RU");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_TITLE", "Dil Seç", "tr");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_DESC", "Aşağıdan bir dil seç. Değişiklik anında uygulanır.", "tr");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL", "İptal", "tr");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_APPLY_HINT", "Uygula", "tr");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL_HINT", "İptal", "tr");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_MOUSE_APPLY_HINT", "Sol tık", "tr");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_TITLE", "选择语言", "zh-CN");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_DESC", "请在下方选择语言。更改会立即生效。", "zh-CN");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL", "取消", "zh-CN");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_APPLY_HINT", "应用", "zh-CN");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL_HINT", "取消", "zh-CN");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_MOUSE_APPLY_HINT", "左键点击", "zh-CN");
        LanguageAPI.AddOrUpdateToken("PELE_LANGUAGE_BUTTON", "Γλώσσα", "el");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_TITLE", "Επιλογή γλώσσας", "el");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_DESC", "Επίλεξε μια γλώσσα παρακάτω. Η αλλαγή εφαρμόζεται αμέσως.", "el");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL", "Ακύρωση", "el");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_APPLY_HINT", "Εφαρμογή", "el");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL_HINT", "Ακύρωση", "el");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_MOUSE_APPLY_HINT", "Αριστερό κλικ", "el");
        LanguageAPI.AddOrUpdateToken("PELE_LANGUAGE_BUTTON", "Ngôn ngữ", "vi");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_TITLE", "Chọn ngôn ngữ", "vi");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_DESC", "Chọn một ngôn ngữ bên dưới. Thay đổi được áp dụng ngay lập tức.", "vi");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL", "Hủy", "vi");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_APPLY_HINT", "Áp dụng", "vi");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL_HINT", "Hủy", "vi");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_MOUSE_APPLY_HINT", "Nhấp chuột trái", "vi");
        LanguageAPI.AddOrUpdateToken("PELE_LANGUAGE_BUTTON", "Idioma", "pt-PT");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_TITLE", "Selecionar idioma", "pt-PT");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_DESC", "Escolha um idioma abaixo. A alteração é aplicada de imediato.", "pt-PT");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL", "Cancelar", "pt-PT");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_APPLY_HINT", "Aplicar", "pt-PT");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL_HINT", "Cancelar", "pt-PT");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_MOUSE_APPLY_HINT", "Botão esquerdo", "pt-PT");
        LanguageAPI.AddOrUpdateToken("PELE_LANGUAGE_BUTTON", "Język", "pl");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_TITLE", "Wybierz język", "pl");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_DESC", "Wybierz język poniżej. Zmiana zadziała od razu.", "pl");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL", "Anuluj", "pl");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_APPLY_HINT", "Zastosuj", "pl");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL_HINT", "Anuluj", "pl");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_MOUSE_APPLY_HINT", "Lewy przycisk", "pl");
        LanguageAPI.AddOrUpdateToken("PELE_LANGUAGE_BUTTON", "Jazyk", "cs");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_TITLE", "Vybrat jazyk", "cs");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_DESC", "Vyberte jazyk níže. Změna se projeví okamžitě.", "cs");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL", "Zrušit", "cs");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_APPLY_HINT", "Použít", "cs");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL_HINT", "Zrušit", "cs");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_MOUSE_APPLY_HINT", "Levé tlačítko", "cs");
        LanguageAPI.AddOrUpdateToken("PELE_LANGUAGE_BUTTON", "Bahasa", "id");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_TITLE", "Pilih Bahasa", "id");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_DESC", "Pilih bahasa di bawah. Perubahan langsung diterapkan.", "id");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL", "Batal", "id");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_APPLY_HINT", "Terapkan", "id");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_CANCEL_HINT", "Batal", "id");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_MOUSE_APPLY_HINT", "Klik kiri", "id");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_MOUSE_APPLY_HINT", "نقر يسار", "ar");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_MOUSE_APPLY_HINT", "बायाँ क्लिक", "hi");
        LanguageAPI.AddOrUpdateToken("SWITCH_LANGUAGE_MOUSE_APPLY_HINT", "คลิกซ้าย", "th");
    }

    private static void SetLanguage(string lang)
    {
        if (_setCurrentLanguageMethod == null)
        {
            LanguagePlugin.Logger?.LogError("SetCurrentLanguage method not found via reflection");
            return;
        }
        try
        {
            if (Language.LanguageConVar.instance != null)
            {
                Language.LanguageConVar.instance.SetString(lang);
                return;
            }

            _setCurrentLanguageMethod.Invoke(null, new object[] { lang });
        }
        catch (Exception ex)
        {
            var msg = ex.InnerException?.Message ?? ex.Message;
            var stack = ex.InnerException?.StackTrace ?? ex.StackTrace;
            LanguagePlugin.Logger?.LogError("Falha ao trocar lingua para '" + lang + "': " + msg);
            LanguagePlugin.Logger?.LogError("  Stack: " + stack);
        }
    }

    private static void ShowLanguageDialog()
    {
        RegisterUiTokens();

        var languages = LanguageNames.GetAvailableLanguages();
        foreach (var lang in languages)
            LanguageAPI.AddOrUpdateToken($"{LanguageTokenPrefix}{lang}", LanguageNames.GetFriendlyName(lang));

        var dialog = SimpleDialogBox.Create(EventSystem.current as MPEventSystem);
        if (dialog == null) return;

        dialog.headerToken      = new SimpleDialogBox.TokenParamsPair { token = "SWITCH_LANGUAGE_TITLE" };
        dialog.descriptionToken = new SimpleDialogBox.TokenParamsPair { token = "SWITCH_LANGUAGE_DESC" };

        foreach (var lang in languages)
        {
            var captured = lang;
            var button = dialog.AddActionButton(() =>
            {
                SetLanguage(captured);
            }, $"{LanguageTokenPrefix}{lang}", destroyDialog: true);
            AddLanguageFlag(button, Language.FindLanguageByName(lang)?.iconSprite);
        }

        var watcherHost = dialog.rootObject != null ? dialog.rootObject : dialog.gameObject;
        var watcher = watcherHost.AddComponent<LanguageDialogCloseWatcher>();
        watcher.dialog = dialog;

        dialog.StartCoroutine(DelayedGridLayout(dialog));
    }

    private class LanguageDialogCloseWatcher : MonoBehaviour
    {
        private float _delay = 0.4f;
        public SimpleDialogBox dialog;
        private bool _closing;

        void Update()
        {
            if (_closing) return;
            _delay -= Time.unscaledDeltaTime;
            if (_delay > 0f) return;

            if (Input.GetKeyDown(KeyCode.Escape) ||
                Input.GetKeyDown(KeyCode.JoystickButton1))
            {
                _closing = true;
                CloseDialog(dialog);
            }
        }
    }

    private static void CloseDialog(SimpleDialogBox dialog)
    {
        if (dialog == null) return;
        var target = dialog.rootObject != null ? dialog.rootObject : dialog.gameObject;
        Object.Destroy(target);
    }

    private static IEnumerator DelayedGridLayout(SimpleDialogBox dialog)
    {
        yield return null;
        ApplyGridLayout(dialog);
    }

    private static void ApplyGridLayout(SimpleDialogBox dialog)
    {
        try
        {
            var container = dialog.buttonContainer;
            if (container == null)
            {
                LanguagePlugin.Logger?.LogWarning("ApplyGridLayout: buttonContainer e null");
                return;
            }

            foreach (var lg in container.GetComponents<LayoutGroup>())
            {
                lg.enabled = false;
                Object.DestroyImmediate(lg, true);
            }

            var grid = container.gameObject.AddComponent<GridLayoutGroup>();
            grid.constraint      = GridLayoutGroup.Constraint.FixedColumnCount;
            grid.constraintCount = 3;
            grid.cellSize        = new Vector2(200, 40);
            grid.spacing         = new Vector2(8, 6);
            grid.startAxis       = GridLayoutGroup.Axis.Horizontal;
            grid.padding.bottom  = FooterHeight;

            var csf = container.GetComponent<ContentSizeFitter>()
                   ?? container.gameObject.AddComponent<ContentSizeFitter>();
            csf.verticalFit   = ContentSizeFitter.FitMode.PreferredSize;
            csf.horizontalFit = ContentSizeFitter.FitMode.PreferredSize;

            AddInputLegend(container);
            LayoutRebuilder.ForceRebuildLayoutImmediate(container);
            WrapGridNavigation(container);

            LanguagePlugin.LogVerbose($"ApplyGridLayout: grid aplicado com {container.childCount} botoes");
        }
        catch (Exception ex)
        {
            LanguagePlugin.Logger?.LogError("Falha ao aplicar grid layout: " + ex.Message);
        }
    }

    private static void WrapGridNavigation(RectTransform container)
    {
        var buttons = new List<MPButton>();
        foreach (var button in container.GetComponentsInChildren<MPButton>())
        {
            if (button.GetComponentInParent<LanguageInputLegendController>() != null) continue;
            buttons.Add(button);
        }
        if (buttons.Count == 0) return;

        int cols = Mathf.Min(3, buttons.Count);
        int rows = (buttons.Count + cols - 1) / cols;

        for (int i = 0; i < buttons.Count; i++)
        {
            var nav = new Navigation { mode = Navigation.Mode.Explicit };

            int col = i % cols;
            int row = i / cols;

            int left  = col > 0 ? i - 1 : i + cols - 1;
            int right = col < cols - 1 ? i + 1 : i - col;
            int up    = row > 0
                ? i - cols
                : (rows - 1) * cols + Mathf.Min(col, buttons.Count - (rows - 1) * cols - 1);
            int down  = row < rows - 1
                ? Mathf.Min(i + cols, buttons.Count - 1)
                : col;

            if (left  >= 0 && left  < buttons.Count) nav.selectOnLeft  = buttons[left];
            if (right >= 0 && right < buttons.Count) nav.selectOnRight = buttons[right];
            if (up    >= 0 && up    < buttons.Count) nav.selectOnUp    = buttons[up];
            if (down  >= 0 && down  < buttons.Count) nav.selectOnDown  = buttons[down];

            buttons[i].navigation = nav;
        }
    }

    private static void AddLanguageFlag(MPButton button, Sprite sprite)
    {
        if (button == null || sprite == null) return;

        var image = new GameObject("PELELanguageFlag", typeof(RectTransform), typeof(Image));
        var rect = image.GetComponent<RectTransform>();
        rect.SetParent(button.transform, false);
        rect.anchorMin = rect.anchorMax = new Vector2(0f, 0.5f);
        rect.anchoredPosition = new Vector2(22f, 0f);
        rect.sizeDelta = new Vector2(24f, 16f);
        var flag = image.GetComponent<Image>();
        flag.sprite = sprite;
        flag.preserveAspect = true;
        flag.raycastTarget = false;

        var text = button.GetComponentInChildren<TMP_Text>();
        if (text != null)
        {
            var margin = text.margin;
            margin.x += 30f;
            text.margin = margin;
        }
    }

    private static void AddInputLegend(RectTransform container)
    {
        if (container.Find(LegendName) != null) return;

        var legend = new GameObject(LegendName, typeof(RectTransform), typeof(LayoutElement),
            typeof(HorizontalLayoutGroup), typeof(LanguageInputLegendController));
        var legendRect = legend.GetComponent<RectTransform>();
        legendRect.SetParent(container, false);
        legendRect.anchorMin = new Vector2(0f, 0f);
        legendRect.anchorMax = new Vector2(1f, 0f);
        legendRect.pivot = new Vector2(0.5f, 0f);
        legendRect.anchoredPosition = Vector2.zero;
        legendRect.sizeDelta = new Vector2(0f, FooterHeight);
        legend.GetComponent<LayoutElement>().ignoreLayout = true;

        var layout = legend.GetComponent<HorizontalLayoutGroup>();
        layout.padding = new RectOffset(8, 8, 0, 0);
        layout.spacing = 12f;
        layout.childAlignment = TextAnchor.MiddleCenter;
        layout.childControlWidth = true;
        layout.childControlHeight = true;
        layout.childForceExpandHeight = false;
        layout.childForceExpandWidth = true;

        var controller = legend.GetComponent<LanguageInputLegendController>();
        controller.eventSystem = EventSystem.current as MPEventSystem;
        controller.applyGlyph = AddLegendItem(legendRect, "UISubmit", "SWITCH_LANGUAGE_MOUSE_APPLY_HINT", "SWITCH_LANGUAGE_APPLY_HINT");
        controller.cancelGlyph = AddLegendItem(legendRect, "UICancel", "SWITCH_LANGUAGE_ESC_HINT", "SWITCH_LANGUAGE_CANCEL_HINT");
    }

    private static InputBindingDisplayController AddLegendItem(RectTransform parent, string actionName, string keyToken, string textToken)
    {
        var item = new GameObject(actionName + "Legend", typeof(RectTransform), typeof(HorizontalLayoutGroup));
        var itemRect = item.GetComponent<RectTransform>();
        itemRect.SetParent(parent, false);

        var layout = item.GetComponent<HorizontalLayoutGroup>();
        layout.spacing = 7f;
        layout.childAlignment = TextAnchor.MiddleCenter;
        layout.childControlWidth = true;
        layout.childControlHeight = false;
        layout.childForceExpandHeight = false;
        layout.childForceExpandWidth = false;

        var itemLayout = item.AddComponent<LayoutElement>();
        itemLayout.minHeight = 30f;
        itemLayout.preferredHeight = 30f;

        var glyphObject = new GameObject("Glyph", typeof(RectTransform));
        glyphObject.SetActive(false);
        var glyphRect = glyphObject.GetComponent<RectTransform>();
        glyphRect.SetParent(itemRect, false);
        glyphRect.sizeDelta = new Vector2(28f, 28f);
        glyphObject.AddComponent<LayoutElement>().preferredWidth = 28f;

        var glyphText = glyphObject.AddComponent<HGTextMeshProUGUI>();
        glyphText.fontSize = 18f;
        glyphText.alignment = TextAlignmentOptions.Center;

        var glyph = glyphObject.AddComponent<InputBindingDisplayController>();
        glyph.actionName = actionName;
        glyph.useExplicitInputSource = true;
        glyph.explicitInputSource = MPEventSystem.InputSource.Gamepad;
        glyphObject.SetActive(true);

        var keyObject = new GameObject("KeyFallback", typeof(RectTransform));
        keyObject.SetActive(false);
        var keyRect = keyObject.GetComponent<RectTransform>();
        keyRect.SetParent(itemRect, false);
        keyRect.sizeDelta = new Vector2(112f, 28f);

        var keyText = keyObject.AddComponent<HGTextMeshProUGUI>();
        keyText.fontSize = 14f;
        keyText.alignment = TextAlignmentOptions.MidlineLeft;
        keyText.enableWordWrapping = false;
        keyText.raycastTarget = false;

        var keyLang = keyObject.AddComponent<LanguageTextMeshController>();
        keyLang.token = keyToken;
        keyObject.SetActive(true);

        var labelObject = new GameObject("Label", typeof(RectTransform));
        labelObject.SetActive(false);
        var labelRect = labelObject.GetComponent<RectTransform>();
        labelRect.SetParent(itemRect, false);
        labelRect.sizeDelta = new Vector2(92f, 28f);

        var labelText = labelObject.AddComponent<HGTextMeshProUGUI>();
        labelText.fontSize = 14f;
        labelText.alignment = TextAlignmentOptions.MidlineLeft;
        labelText.enableWordWrapping = false;
        labelText.raycastTarget = false;

        var lang = labelObject.AddComponent<LanguageTextMeshController>();
        lang.token = textToken;
        labelObject.SetActive(true);

        return glyph;
    }

    private class LanguageInputLegendController : MonoBehaviour
    {
        public MPEventSystem eventSystem;
        public InputBindingDisplayController applyGlyph;
        public InputBindingDisplayController cancelGlyph;

        private void Update()
        {
            var gamepad = eventSystem != null && eventSystem.currentInputSource == MPEventSystem.InputSource.Gamepad;
            SetGlyphVisible(applyGlyph, gamepad);
            SetGlyphVisible(cancelGlyph, gamepad);
        }

        private static void SetGlyphVisible(InputBindingDisplayController glyph, bool visible)
        {
            if (glyph == null) return;

            glyph.gameObject.SetActive(visible);

            var fallback = glyph.transform.parent.Find("KeyFallback");
            if (fallback != null)
                fallback.gameObject.SetActive(!visible);
        }
    }
}
