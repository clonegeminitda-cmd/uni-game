#include <fcitx/addonfactory.h>
#include <fcitx/addoninstance.h>
#include <fcitx/inputcontext.h>
#include <fcitx/inputmethodengine.h>
#include <fcitx/inputpanel.h>
#include <fcitx/instance.h>
#include <fcitx/text.h>
#include <chrono>
#include <cstdlib>
#include <string>

#include "vietime_ffi.h"

namespace {

uint64_t now_ms() {
    using namespace std::chrono;
    return static_cast<uint64_t>(
        duration_cast<milliseconds>(steady_clock::now().time_since_epoch()).count());
}

std::string default_config_path() {
    if (const char* home = std::getenv("HOME")) {
        return std::string(home) + "/.config/vietime/config.json";
    }
    return "vietime_config.json";
}

class VietImeFcitx5Engine final : public fcitx::InputMethodEngineV2 {
public:
    explicit VietImeFcitx5Engine(fcitx::Instance* instance) : instance_(instance) {
        auto path = default_config_path();
        handle_ = vietime_create(path.c_str());
    }

    ~VietImeFcitx5Engine() override {
        if (handle_) {
            vietime_destroy(handle_);
        }
    }

    void activate(const fcitx::InputMethodEntry&, fcitx::InputContextEvent& event) override {
        vietime_on_focus_change(handle_);
        update_preedit(event.inputContext(), "");
    }

    void deactivate(const fcitx::InputMethodEntry&, fcitx::InputContextEvent& event) override {
        commit_and_clear(event.inputContext());
    }

    void reset(const fcitx::InputMethodEntry&, fcitx::InputContextEvent& event) override {
        commit_and_clear(event.inputContext());
    }

    void keyEvent(const fcitx::InputMethodEntry&, fcitx::KeyEvent& event) override {
        if (!handle_) return;
        auto* ic = event.inputContext();
        uint32_t keysym = static_cast<uint32_t>(event.rawKey().sym());
        int32_t pressed = event.isRelease() ? 0 : 1;

        uint32_t mods = 0;
        auto st = event.rawKey().states();
        if (st.test(fcitx::KeyState::Shift)) mods |= 0x01;
        if (st.test(fcitx::KeyState::CapsLock)) mods |= 0x02;
        if (st.test(fcitx::KeyState::Ctrl)) mods |= 0x04;
        if (st.test(fcitx::KeyState::Alt)) mods |= 0x08;
        if (st.test(fcitx::KeyState::Super)) mods |= 0x40;

        char text_buf[256] = {0};
        char preedit_buf[256] = {0};

        VietImeResult res = vietime_process_xkeysym(
            handle_,
            keysym,
            pressed,
            0,
            mods,
            now_ms(),
            1,
            text_buf,
            sizeof(text_buf),
            preedit_buf,
            sizeof(preedit_buf)
        );

        std::string new_preedit(preedit_buf, res.preedit_len);

        if (res.action == VIETIME_ACTION_SWALLOW) {
            event.filterAndAccept();
            return;
        }
        if (res.action == VIETIME_ACTION_REPLACE) {
            preedit_ = new_preedit;
            update_preedit(ic, preedit_);
            event.filterAndAccept();
            return;
        }
        if (res.action == VIETIME_ACTION_PASSTHROUGH && pressed) {
            if (!new_preedit.empty() && new_preedit != preedit_) {
                preedit_ = new_preedit;
                update_preedit(ic, preedit_);
                event.filterAndAccept();
                return;
            }
            if (!preedit_.empty() && new_preedit.empty()) {
                ic->commitString(preedit_);
                preedit_.clear();
                update_preedit(ic, "");
            }
        }
    }

private:
    void commit_and_clear(fcitx::InputContext* ic) {
        if (!preedit_.empty()) {
            ic->commitString(preedit_);
            preedit_.clear();
        }
        vietime_reset_word(handle_);
        update_preedit(ic, "");
    }

    void update_preedit(fcitx::InputContext* ic, const std::string& text) {
        fcitx::Text pre;
        if (!text.empty()) {
            pre.append(text, fcitx::TextFormatFlag::Underline);
            pre.setCursor(static_cast<int>(text.size()));
        }
        ic->inputPanel().setClientPreedit(pre);
        ic->updatePreedit();
    }

    fcitx::Instance* instance_;
    VietImeHandle* handle_ = nullptr;
    std::string preedit_;
};

class VietImeFcitx5Factory final : public fcitx::AddonFactory {
    fcitx::AddonInstance* create(fcitx::AddonManager* manager) override {
        return new VietImeFcitx5Engine(manager->instance());
    }
};

} // namespace

FCITX_ADDON_FACTORY(VietImeFcitx5Factory)
