# Tones
The Tones view is where the user finds, tries, installs, organises and shares presets, models and IRs.

- **Shows**: four tabs: **Community Presets**, **Your Presets**, **TONE3000** and **Models & IRs**.
- **See also**: [presets.md](presets.md) for the preset bar, the preset library and preset details.

## Tones tabs
A strip of tabs across the top switches between the four sections of the Tones view.

- **Available**:
  - **Community Presets** and **TONE3000** need the **Online Tones** feature switch.
  - **Your Presets** and **Models & IRs** are always there.
- **Actions**:
  - **Select a tab**: shows that section.
- **Rules**:
  - The first time, Community Presets is shown. After that the last tab used is remembered.
  - When the remembered tab is not available, the first available one in the order above is shown.
  - Switching off the feature of the tab on screen moves to the first available tab.
  - A section asks its service for content only once it is on screen.
- **Keys**: Left and Right move to the previous and next tab and select it, wrapping at the ends and skipping hidden
  tabs.
- **Small windows**: the tabs stay on one line that scrolls sideways. On a phone they are the menu of the
  [page bar](common-controls.md#page-bar-on-a-phone).
- **See also**: [settings.md](settings.md) for feature switches.

### Tones tab contents
Each tab opens one section, and two of them are specified in their own documents.

- **Shows**:
  - **Community Presets**: presets and packs shared by other players, described below.
  - **Your Presets**: the presets on this machine, described below.
  - **TONE3000**: captures and IRs from TONE3000. See [tone3000.md](tone3000.md).
  - **Models & IRs**: the models and IRs on this machine, and the blends, layouts and composite effects made here.
    See [resources.md](resources.md).

## Community browsing
Community Presets lists what players have shared, with a side bar of sections and a main list.

- **Shows**: the account button, the sections, **Tone Builder**, **Create Pack**, the layout switch and a hint on how to
  share, beside the search row, the list and its footer.
- **Rules**: browsing, previewing and installing need no account.
- **Small windows**:
  - The side bar becomes a row of buttons above the list, with the sections scrolling sideways.
  - On a narrow phone held upright, the sections take a line of their own below the account button.
  - The sharing hint is hidden, and the whole section scrolls as one, so the search row moves out of the way.
  - On a phone the [page bar](common-controls.md#page-bar-on-a-phone) has a menu of the sections, the search and the tags. Its "..." has refresh, the layout
    switch, the account, Publish and Create Pack.
  - On a phone the button for more results is at the end of the list, not under it.

### Community sections
The sections choose which shared content the list shows.

- **Shows**:
  - **Presets**: all community presets, with featured packs above them. This is the first section shown.
  - **Packs**: published packs.
  - **Review Queue**: content waiting for approval, for moderators only.
  - **Installed**: presets and packs installed on this machine.
  - **My Content**: the signed-in user's own presets and packs.
- **Actions**:
  - **Select a section**: shows it, closes an open pack and clears a shared-link filter.
  - **Select Presets**: also clears the search and the tag.

### Community search
A search field and a tag filter narrow the community presets.

- **Available**: in the Presets section only, and not while a shared link is being shown.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| Search field | Finds presets by name, description, creator or tag | Empty |
| **Tags** | Keeps presets with one tag; another takes its place. See [Tag filter](common-controls.md#tag-filter) | The standard tags, without counts; none chosen |
| **Clear** | Empties the field and resets the tag | Disabled when neither is set |

- **States**:
  - Searching: "Searching…".
  - No match: a line naming the text and the tag that found nothing.
- **Rules**:
  - The search runs by itself shortly after typing stops, and at once when the tag changes or Clear is pressed.
  - Results replace the featured packs and the full list, under the title **Search results**.
  - Packs cannot be searched.
  - A reply to an earlier search never replaces a later one.
- **Keys**: Clear puts the cursor back in the field, except on touch devices.

### Community preset list
The Presets section shows featured packs in a strip and every community preset below, newest first.

- **Shows**:
  - One or more strips of featured packs that scroll sideways, each with its own title, such as **Latest Packs**.
  - **Community Presets**: the presets as cards or lines.
  - A footer with **Load More** and the number loaded.
- **Actions**:
  - **Load More**: adds the next 36 presets below those already shown.
- **States**:
  - End of list: the footer reads "{n} loaded, end of results" and Load More is not offered.
  - Empty: "No content yet. Publish the first tone."
  - Failed: "Load failed" with the reason.
  - Featured packs that cannot be loaded are left out without an error.
- **Rules**:
  - There is no choice of sort order.
  - Results are reused for 5 minutes, then asked for again when next shown.
  - Signing in or out, publishing, deleting, installing or moderating asks for the list again.

### Pack list
The Packs section shows published packs, newest first, a page at a time.

- **Shows**: **Latest packs**, with **Previous**, **Next** and the page number below.
- **Actions**:
  - **Previous** and **Next**: replace the list with another page of up to 36 packs.
- **States**: the last page is marked as the end of the results.

### Cards or list layout
A switch shows every section's entries either as cards or as one line each.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Cards** | Shows each entry as a card with its description, tags and creator | On |
| **List** | Shows each entry on one line: title, badges, creator and buttons | Off |

- **Rules**:
  - The choice applies to all sections and is remembered.
  - Featured packs stay in a sideways strip in both layouts.
- **Small windows**: on a phone held upright, the list leaves out the creator. On a phone on its side, featured packs
  are lines in both layouts.

### Community preset card
A card sums up one shared preset and offers what can be done with it.

- **Shows**:
  - Title, description, tags and number of downloads, shortened as in 1.2K.
  - The creator's picture, name and handle.
  - A status badge when it is not approved: draft, pending review or rejected.
  - A moderator's note, in My Content and to moderators only.
- **Actions**:
  - **Select the card**: opens the preset's details.
  - **View preset details**: the same.
  - **Preview preset**: plays the preset without installing it.
  - **Download preset**: installs it.
  - **Share preset**: copies a link to it.
- **States**:
  - Busy: the pressed button shows progress until it finishes.
  - Previewing: the preview button is highlighted and reads **Previewing preset**.
  - Installed: the download button is disabled and reads **Preset already installed**.

### Pack card
A pack card shows a published pack with its picture and offers to open or install it.

- **Shows**: the pack picture, title, description and creator, and the same status badge and note as a preset card.
- **Actions**:
  - **Open pack**: shows the pack's contents.
  - **Download pack**: installs the whole pack. Disabled when it is installed.
  - **Share pack**: copies a link to it.
- **Rules**: selecting the body of the card does nothing.

### Share links
Every preset and pack has a link that opens it for anyone who has it.

- **Actions**:
  - **Share**: copies the link and shows a notification with it.
  - **Open a shared link in the app**: goes to Community Presets and shows only that preset or pack.
  - **Clear filter**: goes back to the normal list.
- **States**: when copying fails, a dialog shows the link so it can be copied by hand.
- **Rules**:
  - A shared pack opens its contents straight away.
  - While a shared link is shown, a bar above the list says which preset or pack it is.

## Community preset details
Details, preview and install let the user judge a shared preset before keeping it.

### Shared preset details
A modal shows everything about a community preset, including its chain.

- **Opens from**: a community preset card, or a row of an open pack.
- **Shows**:
  - Title and badges: **Community Preset**, **Featured**, **Installed**, its type and its status when not approved.
  - Description, tags, downloads, average rating with the number of ratings, and favourites.
  - The creator's picture, name, handle and bio, and any moderator's note.
  - The chain, read only, with a tab for each scene when there are several.
  - The models, IRs and blends used, each marked as included, already in the library or fetched from TONE3000.
  - Number of effects and scenes, input target and level trims when set.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Share** | Copies the link | |
| Demo audio list, play and repeat | Plays a recorded guitar through this preset | Shared with the rest of the app |
| **Preview** | Plays the preset without installing it; reads **Previewing · Stop** while on | Off |
| **Download** | Installs the preset | Disabled and reads **Installed** once installed |
| **Close** | Closes the modal | |

- **Actions**:
  - **Select a scene**: shows its chain, and switches the sound to it when the preset is being previewed.
  - **Play demo audio**: starts the preview first when it is not on.
  - **Previewing · Stop**: ends the preview, stops the demo audio and brings back the earlier preset.
- **States**:
  - The card's text shows at once; the chain follows with "Loading signal chain…".
  - Failed: "Could not load signal chain" with the reason.
- **Rules**:
  - Missing models are not marked as missing, since installing brings them.
  - Closing the modal does not end the preview.
- **See also**: [presets.md](presets.md) for the details of a local preset.

### Preset preview
Preview plays a shared preset temporarily, so it can be heard before it is installed.

- **Opens from**: the preview button on a community card, in shared preset details and in an open pack.
- **Shows**: the preset bar's selector is replaced by "Previewing preset: {title}" and a × button.
- **Actions**:
  - **×**: ends the preview and loads the saved copy of the earlier preset.
  - **Preview another**: replaces the current preview; × still returns to the preset from before the first one.
  - **Download**: is how a previewed preset is kept.
- **States**:
  - Failed: what was playing goes on playing.
  - Missing models: the preview plays without them and a notification, "Preview is missing models", names them.
- **Rules**:
  - Nothing is saved: no preset, blend, model or IR is added to the library.
  - Models from TONE3000 that are not in the library are fetched for the preview only.
  - When the current preset has unsaved changes, starting a preview asks whether to save them.
  - Loading any preset, from the library, a pad, a setlist or MIDI, ends the preview.
- **Small windows**: the "Previewing preset" banner is not shown; the preview is ended from preset details or by loading
  a preset.

### Community installation
Installing adds a shared preset or pack, with its models, IRs and blends, to this machine.

- **Opens from**: the download buttons on cards, in preset details and in an open pack.
- **Actions**:
  - **Download preset**: installs without asking, then loads the preset.
  - **Download pack**: first shows how many presets, models, IRs, blends and TONE3000 models and IRs it holds, and asks
    to confirm; then installs them and loads the last one.
- **States**:
  - Done: "Preset imported", or "Presets imported" with the number.
  - Some models not available: a dialog, "Some models are missing", names them. The presets are installed with those
    slots empty.
  - Failed: "Import failed" with the reason.
- **Rules**:
  - A pack's presets go into a preset folder named after the pack.
  - Models and IRs already in the library are used again, not added twice.
  - TONE3000 models are fetched from TONE3000 during the install.
  - When the current preset has unsaved changes, loading the new one asks first. Declining keeps the current preset; the
    install stands.
- **See also**: [presets.md](presets.md) for importing preset files.

### Ratings and favourites sharing
Favouriting or rating an installed community preset is also counted in the community when signed in.

- **Rules**:
  - The heart and stars are those of the local preset; there are none in Community Presets itself.
  - The community shows the totals in preset details.
  - Signed out, the favourite and rating stay on this machine.

## Packs
A pack is a published collection of presets with a title, a description and a picture.

### Pack contents
A modal shows a pack's cover and lists its presets.

- **Opens from**: **Open pack** on a pack card, or a shared pack link.
- **Shows**:
  - Cover picture, title, description and number of presets.
  - The presets in the pack's order, each with title, description and tags.
- **Actions**:
  - **Share pack**: copies the link.
  - **Download pack**: installs the whole pack. Disabled when it is installed.
  - **View preset details**, **Preview** and **Download** on a row: act on that preset only.
  - **×** or a press outside: closes the pack.
- **States**: empty: "No presets in this pack."
- **Rules**: moderators also get buttons to feature, edit and delete the pack.

### Pack editor
A modal creates a pack from the user's own shared presets, or changes one.

- **Available**: signed in. Signed out, **Create Pack** is disabled and says "Sign in to create packs".
- **Opens from**: **Create Pack** in Community Presets, **Edit Pack** on the user's own pack, **+ New Pack** when
  publishing a preset, or a preset folder's menu.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Pack Title** | Names the pack | Required |
| **Description** | Describes the pack | Optional |
| **Pack Image** | Chooses a picture file | Optional; editing keeps the old picture unless a new one is chosen |
| **My Published Presets** | Ticks the presets to include | At least one |
| **Cancel** | Closes without saving | |
| **Save Draft** | Saves the pack without publishing it and leaves the editor open | |
| **Publish Pack** | Saves and publishes the pack | |

- **States**:
  - No presets to choose: "No published presets yet. Publish a preset first."
  - Missing input: "Pack title is required." or "Select at least one preset."
  - Working: the controls are disabled, progress is shown and the modal cannot be closed.
  - A pack that cannot be loaded for editing shows the reason and cannot be saved.
  - Published: "Pack published.", or a note that it waits for a moderator when the creator is reviewed first.
- **Rules**:
  - Publishing a pack also publishes any draft presets in it.
  - A new pack with the title of one of the user's packs asks to update that one. Updating keeps its link and downloads
    and takes out presets that are not ticked. Declining saves nothing.
- **Small windows**: on a phone on its side the buttons are beside the title and the form has two columns: the title, the
  description and the image, then the presets, which scroll by themselves.

### Pack from a preset folder
A preset folder can be published as a pack in one go, uploading its presets as needed.

- **Opens from**: a folder's menu in the preset library. See [presets.md](presets.md).
- **Shows**: the pack editor titled **Create Pack from Folder**, with the folder's name as the title and all its presets
  ticked.
- **States**:
  - Each preset says what will happen: "On Community", "Updates on Community", "Uploads as a draft" or "From
    Community".
  - Empty folder: "This folder has no presets."
  - Uploading: "Uploading preset 1 of 5" with its name.
  - A preset that cannot be published is named, with the advice to untick it.
- **Rules**:
  - A preset installed from another creator cannot be ticked.
  - The sharing terms must be accepted before the first upload.
  - Signed out, the sign-in modal opens first, and the pack editor once the user has signed in.

### Installed community content
The Installed section lists every preset and pack installed on this machine and can remove them.

- **Shows**: under **Installed Packs**, each entry's title, where it came from, when it was installed, its number of
  presets, models and IRs, and its file name when it came from a file.
- **Actions**:
  - **Delete installed pack**: asks to confirm, with the counts, then removes its presets.
- **States**: empty: "No installed packs yet. Import a zip or Community pack first."
- **Rules**:
  - Sources are Community, a generated pack or an imported file.
  - Presets installed one at a time are listed as well.
  - Models and IRs that other presets still use are kept.
  - When the preset being played is removed, the first remaining preset is loaded.
  - An entry goes away by itself once all its presets have been deleted.

## Publishing
Publishing shares one of the user's presets with the community, with its models and IRs where that is allowed.

### Publish preset
A modal collects the title, description and tags of a preset and uploads it.

- **Available**:
  - A preset must be loaded.
  - The preset must not come from another creator; the user is told to save a copy first.
  - The user must be signed in; otherwise the [sign-in modal](#sign-in-by-email-code) opens, and this one once they have
    signed in.
- **Opens from**: **Publish to Community** in the preset options menu. See [presets.md](presets.md).
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Title** | Names the shared preset | The preset's name; also used when left blank |
| **Description** | Describes it | The preset's description |
| **Tags** | Turns the standard tags, and any other the preset has, on or off | The preset's tags |
| **+ New Pack** | Makes a new pack with this preset after publishing | Off |
| Draft pack list | Adds the preset to one of the user's draft packs after publishing | None |
| **Cancel** | Closes without publishing | |
| **Upload + Publish** | Uploads and publishes; reads **Update Published Preset** when it is already shared | |

- **States**:
  - Cannot be published: the button is disabled and the reason is shown, such as a fault in the chain.
  - Already shared: a line names the shared preset and says that publishing again updates it.
  - Working: the controls are disabled and progress is shown.
  - Failed: the reason is shown and the modal stays open.
- **Rules**:
  - The preset must have at least one effect.
  - A drive, an amp or a model of one must not come after a cabinet or a full-rig model, in any scene. The reason names
    both effects, the scene, and how many more such problems there are. A model whose kind is not known is allowed.
  - New Pack and an existing draft pack cannot both be chosen.
- **Small windows**: on a phone on its side the buttons are beside the title and the form has two columns: the title and
  the description, then the tags and the pack. What it has to say, such as why it cannot be published, stays in sight.

### Publishing steps
Publishing runs a fixed series of checks, and stopping at any of them publishes nothing.

- **Actions**:
  - **Unsaved changes**: a dialog explains that the last saved version is uploaded and offers **Publish saved version**.
  - **Sharing terms**: shown when the user has not accepted them yet.
  - **Same title**: when the user already shares a preset with this title, a dialog offers to update it.
  - **Finish**: the share link is copied, a notification says so, and the new or draft pack step follows.
- **Rules**:
  - Updating keeps the shared preset's link, downloads and ratings.
  - A preset is live at once, unless the creator's work is reviewed first; then it is listed once a moderator approves
    it, and the link works from then on.

### Sharing terms
A modal asks the creator to agree that shared presets are free for anyone to use.

- **Shows**: **Share Preset Terms**, the CC0 dedication in plain words and a tick box.
- **Actions**:
  - **Agree and Continue**: accepts the terms and goes on publishing. Disabled until the box is ticked.
  - **Cancel**: stops publishing.
- **Rules**: asked once per account, and again when the terms change.

### Models and IRs in shared presets
What happens to a preset's models and IRs depends on whether they may be passed on.

- **Rules**:
  - Models and IRs that did not come from TONE3000 are uploaded with the preset.
  - TONE3000 files are never uploaded. The preset names them, and each person who installs it gets them from TONE3000.
  - Blends used by the preset are included.
  - A TONE3000 model whose origin is not known cannot be shared, and publishing stops with its name.

## Community account
An account lets the user publish, make packs and manage what they have shared.

- **Rules**:
  - There is no password. Signing in uses a code sent by email.
  - The sign-in is remembered. When it runs out, the user is signed out.

### Sign in by email code
The **Sign in** modal asks for an email address, and then for the code sent to it.

- **Opens from**: **Sign In** at the top of Community Presets, or any action that needs an account.
- **Shows**, one step at a time:
  - **Email step**: "Sign in with your email. We'll send you a code.", **Email** and **Send Code**. Opened by an action
    that needs an account it says why, such as "Sign in to publish. We'll email you a code."
  - **Code step**: "We sent a code to {email}. Enter it here.", **One-time Code** and **Sign In**.
- **Actions**:
  - **Send Code**: sends the code and goes to the code step.
  - **Sign In**: signs in with the code.
  - **Use another email**: goes back to the email step.
- **States**:
  - "Sending code..." and "Signing in..." while it works.
  - Missing input: "Enter an email address" or "Enter email and code".
  - Failed: "Send code failed" or "Sign-in failed" with the reason.
- **Rules**:
  - Signing in with a new address creates the account; there is no separate registration.
  - A successful sign-in closes the modal, goes on with what the user was doing, and loads the list again.
- **Keys**: the box of each step has the focus. Enter does what the step's button does.

### Creator profile
Once signed in, the Account modal edits the public profile shown beside shared content.

- **Opens from**: the account button, which shows the creator name, or the email address when no name is set.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Creator Name** | The public name | Up to 80 characters |
| **Bio** | A short public text | Optional, up to 600 characters |
| **Avatar Image** | Chooses a picture file and previews it | Optional |
| **Save Profile** | Saves the three fields | |
| **Sign Out** | Signs out without asking and closes the modal | |

- **States**: "Saving profile...", "Uploading avatar...", "Profile saved." or "Profile save failed" with the reason.
- **Rules**: signing out also closes the publish and pack modals.

### My Content
My Content lists everything the signed-in user has shared, in any state.

- **Shows**: **My presets on Community** and **My packs on Community**, with status badges and any
  moderator's note.
- **Actions**:
  - The same actions as on a community card.
  - **Edit Pack**: opens the pack editor.
  - **Delete**: asks to confirm and cannot be undone.
- **States**: signed out: "Sign in to view your content."
- **Rules**: deleting removes the shared copy only; the preset on this machine stays.

## Moderation
Moderators approve, correct, feature and remove what players share.

- **Available**: to signed-in moderators only. Nobody else sees any of these controls.

### Review queue
The Review Queue section lists presets and packs that wait for approval.

- **Shows**: **Presets Awaiting Approval** and **Packs Awaiting Approval**.
- **Actions**:
  - **Approve**: publishes the entry at once.
  - **Reject**: asks for a reason, which may be left empty, then rejects it. The creator is emailed the reason and sees
    it in My Content.

### Moderator card actions
A menu on every shared card gives moderators quick actions.

- **Available**: on every card outside the Installed section. In My Content it only offers Feature.
- **Opens from**: the **Admin actions** button on a card; the same actions are buttons in an open pack.
- **Actions**:
  - **Feature** or **Unfeature**: adds it to or removes it from the featured content. Approved content only.
  - **Edit**: opens the moderator edit modal.
  - **Delete**: asks to confirm, then removes it.

### Moderator edit
A modal lets a moderator correct a preset or pack, change its status and write to its creator.

- **Shows**: the current status, the creator and the last note.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Title** | Changes the title | Required |
| **Description** | Changes the description | |
| **Tags** | Changes the tags | Presets only |
| **Replace Image** | Chooses a new picture | Packs only |
| **Presets in Pack** | Takes out presets that are unticked | Packs only |
| **Featured** | Features the content | Approved content only |
| **Note to the creator** | A message kept with the content | Up to 2000 characters |
| **Email the creator** | Sends the note by email as well | On |
| **Review this creator's tones before they go live** | Holds the creator's future uploads for approval | As set for the creator |
| **Delete** | Removes the content after confirming | |
| **Cancel** | Closes without saving | |
| **Save** | Saves the changes | |

- **Actions**:
  - **Approve**: publishes the content. Offered when it is pending, a draft or rejected.
  - **Reject**: asks to confirm. Offered when it is pending.
  - **Unpublish**: asks to confirm, then takes the content off the lists. Offered when it is approved.
  - **Send Note Only**: sends the note without changing the status.
- **States**: while saving, the controls are disabled and the modal cannot be closed.
- **Rules**: the review setting takes effect at once and shows how many of the creator's tones are live, waiting, drafts
  or rejected.

## Your Presets
Your Presets shows the preset library full size, with a setlist beside it.

- **Shows**: a folder tree, a tool row, a row with New folder, the tag filter and the sort, the list of presets and the setlist panel.
- **Actions**:
  - Everything that the preset library's own list and folders do. See [presets.md](presets.md#preset-library).
  - Press a preset: loads it.
  - **Drag a preset** onto a setlist pad or a folder: puts it there.
- **Rules**:
  - It is the same list as the library under the preset name. The folder, search, source, tags and sort chosen in one are
    chosen in the other.
- **Keys**: on touch, a line is held for a moment before it can be dragged, so that a swipe scrolls the list.
- **Small windows**:
  - The folders, list and setlist get narrower first; then the setlist moves below the list.
  - On a short screen the setlist stays beside the list.
  - On a phone the list has the page to itself. The [page bar](common-controls.md#page-bar-on-a-phone) has the folder on show, which opens the folders over
    the list, the search, **Filter** with the source, the sort and the tags, and the setlist's button.
  - On a phone the setlist is closed until asked for, each session. It opens beside the list, or under it upright.
- **See also**: [presets.md](presets.md)

### Your Presets tool row
A row of controls over the list searches and filters it.

- **Shows**: the number of presets, such as "12 presets", or "3 of 12 presets" when filtered.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| Search | Finds presets by name, description, tag, folder, effect or model | Empty |
| Source | Keeps the user's presets or the factory ones | **All**, **User**, **Factory**; All |
| **Setlist** | Shows or hides the setlist panel | On, remembered |

- **Small windows**: on a short screen with the setlist shown, the number of presets is left out.

### Setlist panel
A panel beside the list builds setlists by dragging presets onto numbered pads.

- **Shows**: the current setlist's number, name and pads, its number of presets, and a line of help.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Add setlist** | Creates the next setlist and opens its name for editing | |
| Setlist list | Goes to any setlist | Shown with more than one |
| Previous setlist, next setlist | Go one setlist back or on; each names its neighbour | Disabled at the ends |
| **Edit** | Opens the setlist's name with **Save**, **Cancel** and **Delete** | |
| **Pads** | Sets the pads shown per setlist | 4, 6 or 8; shared with the performance pads |

- **Actions**:
  - **Select a pad**: loads its preset, asking first when there are unsaved changes.
  - **Drop a preset on a pad**: puts it there, asking first when it replaces another.
  - **Drop a preset elsewhere on the panel**: puts it on the first empty pad.
  - **Drag a pad onto a filled pad**: moves it to that place in the order.
  - **Drag a pad onto an empty pad**: moves it there and empties the first one.
  - **× on a pad**: empties it without asking.
  - **Delete** a setlist: asks to confirm.
- **States**: with no setlist, the panel says to add one and drag presets onto its pads.
- **Rules**:
  - A blank name is refused.
  - The current pad is highlighted and reads **Current**.
- **Keys**: while editing the name, Enter saves and Escape cancels. On touch, hold a pad before dragging it.
- **See also**: [presets.md](presets.md) for setlists and performance pads.

## AI Tone Builder
The Tone Builder researches the rig behind an artist or a song and builds presets for it.

- **Available**: the AI Tone Builder feature switch is on and the service allows it for the signed-in account. The
  **Tone Builder** button stays hidden until the service confirms.
- **Opens from**: **Tone Builder** in the side bar of Community Presets.
- **States**:
  - Signed out: the [sign-in modal](#sign-in-by-email-code) opens first, and the Tone Builder once the user has signed
    in.
  - Closed for the day or over its spending limit: "Tone Builder unavailable" with the service's message.
- **Rules**:
  - Nothing is downloaded or saved until the user has reviewed the proposal.
  - Prices and the user's remaining allowance for research are not shown.
  - Opening it again resumes research or a build in progress, or a result that is not published yet.

### Tone request form
The first step describes the tone to research.

- **Shows**: a hint for each level of Thinking, from fastest and cheapest to slowest and costliest, and a note that
  research takes a minute or two and that the results are published to the community.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Artist** | Who played it | Empty |
| **Song or record** | Which recording | Optional |
| **Style or notes** | Any other description | Optional |
| **Instrument** | Guitar or bass | **Guitar** |
| **Thinking** | How long and how widely it searches | **Quick**, **Balanced**, **Thorough**, **Deep**; Thorough |
| **Only openly licensed captures** | Leaves out captures with other licences | Off |
| **Cancel** | Closes the Tone Builder | |
| **Research tone** | Starts | |

- **States**: nothing entered: "Name an artist or song, or describe the tone."
- **Rules**: at least one of artist, song and notes is needed.

### Existing community tones check
Before researching, the Tone Builder offers community presets and packs for the same artist or song.

- **Shows**: up to 8 matches, best first, with packs before presets.
- **Actions**:
  - **Preview**: plays a matching preset without installing it.
  - **Install**: installs the match.
  - **Back**: returns to the form.
  - **Build anyway**: starts the research.
- **Rules**: shown once for a subject, and skipped when nothing matches.

### Tone research progress
While research runs, the Tone Builder shows what it is doing step by step.

- **Shows**: the current status and the list of steps so far.
- **Actions**:
  - **Stop**: ends the research. Closing the modal does the same.
- **States**: research that has not finished after 15 minutes is given up with an error.

### Tone proposal review
The proposal shows the pack that would be built, for the user to accept or drop.

- **Shows**:
  - The pack's picture, title and description.
  - Each preset with its tuning, description and up to 3 scenes, each drawn as a chain. Stand-ins for gear that could
    not be found are marked.
  - **Captures**: each model or IR with creator, source, licence and whether it is installed or will be downloaded.
  - What the research could not confirm, and checks for the user to look at.
- **Actions**:
  - **New artwork**: draws another picture; the button shows how many tries are left.
  - **Start over**: returns to the form.
  - **Download and build**: gets the captures and builds the presets. Reads **Build presets** when nothing needs
    downloading.
- **States**: picture being drawn: "Drawing…". No picture: "No artwork yet".

### Tone build and results
Building downloads the captures, balances the loudness of the scenes, saves the presets and publishes them.

- **Shows**:
  - While building: progress. The modal cannot be closed.
  - Afterwards: the number of presets saved, whether they were published, and how many scenes were balanced, with a
    list of those that were not.
- **Actions**:
  - **Play the first one**: loads the first preset.
  - **Try publishing again**: offered when publishing failed.
  - **Close**: closes the Tone Builder.
- **States**:
  - Done: a notification, "Presets built".
  - Failed: "Build failed" with the reason, back at the review.
- **Rules**:
  - The presets go into a preset folder named "Tone Builder" and the subject.
  - Scenes are balanced to -18 LUFS on a demo guitar recording.
  - The pack is always published to the community, under the Soundshed name.
