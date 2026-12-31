import SwiftUI
import TomCore

struct RootView: View {
    @ObservedObject var window: WindowModel
    @ObservedObject var meetings: MeetingsModel
    @ObservedObject var options: OptionsModel
    @ObservedObject var models: ModelsModel

    var body: some View {
        Group {
            if options.isSetUp {
                HStack(spacing: 0) {
                    Sidebar(window: window, meetings: meetings, options: options)
                        // The page would otherwise cover half of the edge to grab.
                        .zIndex(1)
                    page.frame(maxWidth: .infinity, maxHeight: .infinity).overlay(alignment: .bottom) { notice }
                }
            } else {
                WelcomeView(options: options, models: models)
            }
        }
        .animation(.snappy(duration: 0.25), value: window.notice)
        .background(Theme.background)
        .tint(accent.fill)
        .environment(\.accent, accent)
        .environmentObject(window.vocabulary)
        .ignoresSafeArea()
        .dismissalConfirmationDialog("A model isn’t ready yet", shouldPresent: models.isBusy) {
            Button("Stop and Close", role: .destructive) { models.stopForClosing() }
            Button("Keep the Window Open", role: .cancel) {}
        } message: {
            Text("If you close Tom’s window now, the download stops. You can continue it later.")
        }
    }

    private var accent: Accent { Accent(options.accentColor) }

    @ViewBuilder private var notice: some View {
        if let text = window.notice {
            Text(text)
                .font(Theme.sans(13, .medium)).foregroundStyle(Theme.background)
                .padding(.horizontal, 18).padding(.vertical, 11)
                .background(Theme.text, in: .rect(cornerRadius: Corner.card))
                .padding(.horizontal, 24).padding(.bottom, 22)
                .transition(.move(edge: .bottom).combined(with: .opacity))
        }
    }

    @ViewBuilder private var page: some View {
        switch window.pane {
        case .dictations: DictationsPane(model: window.dictations, options: options)
        case .meetings: MeetingsPane(model: meetings)
        case .vocabulary: VocabularyPane(model: window.vocabulary)
        case .models: ModelsPane(models: models)
        case .shortcuts: ShortcutsPane(model: options)
        case .settings: SettingsPane(model: options)
        }
    }
}

private struct Sidebar: View {
    @ObservedObject var window: WindowModel
    @ObservedObject var meetings: MeetingsModel
    @ObservedObject var options: OptionsModel
    // Kept here, so that only the sidebar is drawn again while the user drags its edge.
    @StateObject private var width = Local(Settings().sidebarWidth)

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack(spacing: 10) {
                Drawing(name: "logo", size: 30, color: options.accentColor)
                Text("Tom").font(Theme.sans(17, .semibold)).kerning(-0.3).foregroundStyle(Theme.text)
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
            BuiltBy().padding(.top, 14).padding(.leading, 8)
        }
        .padding(.horizontal, 12)
        .padding(.top, 58)
        .padding(.bottom, 16)
        .frame(width: width.value)
        .background(Theme.sidebar)
        .overlay(alignment: .trailing) { SidebarEdge(width: $width.value) }
    }

    private var hints: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(options.holdsToTalk ? "Hold and speak" : "Press and speak").font(Theme.sans(12)).foregroundStyle(Theme.muted)
            ForEach(ShortcutAction.allCases.filter { $0.language != nil }, id: \.self) { action in
                HStack {
                    Text(action.language?.name ?? "").font(Theme.sans(13)).foregroundStyle(Theme.text)
                    Spacer(minLength: 4)
                    Text(options.shortcut(for: action)?.name ?? "").font(Theme.sans(12, .medium)).foregroundStyle(Theme.muted)
                }
            }
        }
        .card(padding: 14)
    }
}

/// The line beside the sidebar. Dragging it changes the width, and a double click brings back the usual one.
private struct SidebarEdge: View {
    @Binding var width: Double
    @StateObject private var widthBefore = Local<Double?>(nil)

    var body: some View {
        Rectangle().fill(Theme.border).frame(width: 1)
            .overlay { Color.clear.frame(width: 11).contentShape(.rect).gesture(drag).onTapGesture(count: 2, perform: reset) }
            .pointerStyle(.columnResize)
            .accessibilityHidden(true)
    }

    private var drag: some Gesture {
        DragGesture(minimumDistance: 1, coordinateSpace: .global)
            .onChanged { change in
                let before = widthBefore.value ?? width
                widthBefore.value = before
                width = min(max(before + change.translation.width, 176), 300)
            }
            .onEnded { _ in
                widthBefore.value = nil
                Settings().sidebarWidth = width
            }
    }

    private func reset() {
        width = Settings.usualSidebarWidth
        Settings().sidebarWidth = width
    }
}

private struct SidebarItem: View {
    let pane: Pane
    let isSelected: Bool
    let isRecording: Bool
    let select: () -> Void
    @Environment(\.accent) private var accent
    @StateObject private var isHovered = Local(false)

    var body: some View {
        Button(action: select) {
            HStack(spacing: 11) {
                Image(systemName: pane.icon)
                    .font(.system(size: 13, weight: .medium))
                    .foregroundStyle(isSelected ? accent.fill : Theme.muted)
                    .frame(width: 18)
                Text(pane.rawValue).font(Theme.sans(13.5, .medium)).foregroundStyle(isSelected ? Theme.text : Theme.muted)
                Spacer()
                if isRecording { Circle().fill(accent.fill).frame(width: 7, height: 7).accessibilityLabel("Recording") }
            }
            .padding(.horizontal, 10)
            .frame(height: 36)
            .background(isSelected ? Theme.selected : isHovered.value ? Theme.raised.opacity(0.6) : .clear, in: .rect(cornerRadius: Corner.control))
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .onHover { isHovered.value = $0 }
        .accessibilityAddTraits(isSelected ? .isSelected : [])
    }
}
