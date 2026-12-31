import SwiftUI
import TomCore

struct RootView: View {
    @ObservedObject var window: WindowModel
    @ObservedObject var meetings: MeetingsModel
    @ObservedObject var options: OptionsModel
    @ObservedObject var languages: LanguagesModel

    var body: some View {
        Group {
            if options.isSetUp {
                HStack(spacing: 0) {
                    Sidebar(window: window, meetings: meetings, options: options)
                    Rectangle().fill(Theme.border).frame(width: 1)
                    page.frame(maxWidth: .infinity, maxHeight: .infinity).overlay(alignment: .bottom) { notice }
                }
            } else {
                WelcomeView(options: options, languages: languages)
            }
        }
        .animation(.snappy(duration: 0.25), value: window.notice)
        .background(Theme.background)
        .tint(Theme.accent)
        .ignoresSafeArea()
    }

    @ViewBuilder private var notice: some View {
        if let text = window.notice {
            Text(text)
                .font(Theme.sans(13, .medium)).foregroundStyle(Theme.background)
                .padding(.horizontal, 18).padding(.vertical, 11)
                .background(Theme.text, in: .capsule)
                .padding(.horizontal, 24).padding(.bottom, 22)
                .transition(.move(edge: .bottom).combined(with: .opacity))
        }
    }

    @ViewBuilder private var page: some View {
        switch window.pane {
        case .dictations: DictationsPane(model: window.dictations, options: options)
        case .meetings: MeetingsPane(model: meetings)
        case .shortcuts: ShortcutsPane(model: options)
        case .settings: SettingsPane(model: options, languages: languages)
        }
    }
}

private struct Sidebar: View {
    @ObservedObject var window: WindowModel
    @ObservedObject var meetings: MeetingsModel
    @ObservedObject var options: OptionsModel

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack(spacing: 10) {
                Logo(size: 30)
                Text("TOM").font(Theme.sans(17, .semibold)).kerning(-0.3).foregroundStyle(Theme.text)
            }
            .padding(.leading, 8)
            .padding(.bottom, 22)
            ForEach(Pane.allCases) { pane in
                SidebarItem(pane: pane, isSelected: window.pane == pane, isRecording: pane == .meetings && meetings.isRecording) {
                    window.pane = pane
                }
            }
            Spacer()
            hints
        }
        .padding(.horizontal, 12)
        .padding(.top, 58)
        .padding(.bottom, 16)
        .frame(width: 212)
        .background(Theme.sidebar)
    }

    private var hints: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(options.holdsToTalk ? "Hold and speak" : "Press and speak").font(Theme.sans(12)).foregroundStyle(Theme.muted)
            ForEach(ShortcutAction.allCases.filter { $0.language != nil }, id: \.self) { action in
                HStack {
                    Text(action.language?.name ?? "").font(Theme.sans(13)).foregroundStyle(Theme.text)
                    Spacer()
                    Text(options.shortcut(for: action)?.name ?? "").font(Theme.sans(12, .medium)).foregroundStyle(Theme.accentText)
                }
            }
        }
        .card(padding: 14)
    }
}

private struct SidebarItem: View {
    let pane: Pane
    let isSelected: Bool
    let isRecording: Bool
    let select: () -> Void
    @StateObject private var isHovered = Local(false)

    var body: some View {
        Button(action: select) {
            HStack(spacing: 11) {
                Image(systemName: pane.icon)
                    .font(.system(size: 13, weight: .medium))
                    .foregroundStyle(isSelected ? Theme.accent : Theme.muted)
                    .frame(width: 18)
                Text(pane.rawValue).font(Theme.sans(13.5, .medium)).foregroundStyle(isSelected ? Theme.text : Theme.muted)
                Spacer()
                if isRecording { Circle().fill(Theme.accent).frame(width: 7, height: 7).accessibilityLabel("Recording") }
            }
            .padding(.horizontal, 10)
            .frame(height: 36)
            .background(isSelected ? Theme.selected : isHovered.value ? Theme.raised.opacity(0.6) : .clear, in: .rect(cornerRadius: 9))
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .onHover { isHovered.value = $0 }
        .accessibilityAddTraits(isSelected ? .isSelected : [])
    }
}
