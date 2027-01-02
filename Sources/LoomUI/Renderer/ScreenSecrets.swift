import LoomCore

extension Screen {
    public func setSecretText(_ text: String?, for name: String) {
        guard !name.isEmpty, type.setSecret(text, for: name) else { return }
        type.privatePage = type.secrets.isEmpty ? 0 : runtime.handle?.id ?? 0
        holdsOldSecrets = true
        runtime.invalidateAllLayout()
        requestHostFrame(260)
    }
}
