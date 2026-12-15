# Share a Short · experimental

This optional Chrome / Edge extension shares one visible YouTube Short with OpenDive. It uses the active tab permission when you click the extension. No browser history or permanent site access is requested.

1. In the extensions manager enable Developer mode and **Load unpacked**. Select the `extension` folder. Review the source first.
2. Start OpenDive. Copy the bridge session token from Settings. Keep the token private and replace it on the clipboard after pairing.
3. On a playing Short, click the extension, paste the token, verify the port matches Settings and select **Share this Short**. The badge shows **ON** after the desktop app acknowledges a sample.
4. Ask OpenDive what it can see. **Stop sharing** ends the session. Switching tabs, losing the player, detecting a different page, or reaching two minutes also stops sharing.

Every two seconds the extension sends the canonical Short link, title, playback position, duration and visible caption text to the desktop bridge on the configured port (default 47821). The current sample can go to your selected model when the active window title matches. A changed page can take one sampling interval to detect. Caption availability varies. No audio stream, other tabs, account analytics or background navigation are included. Browser titles can be ambiguous. Confirm the requested clip before relying on an analysis.
