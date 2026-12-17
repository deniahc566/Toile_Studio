# 35: My fabrics across projects

**What to build:** A fabric that the user measured (ticket 26) or edited is kept on the device, in "My fabrics", and can be added to any project, like a library preset. Today a measured fabric belongs to one project only.

**Blocked by:** None (can start immediately)

**Status:** done (export and import of one fabric as a file is left out; it was optional)

- [x] "Save to My fabrics" on a project fabric in the inspector keeps a copy on the device (with the projects' storage), with its values, color, measurements and date.
- [x] A fabric measured with "Measure a fabric" goes to My fabrics too (the dialog says so).
- [x] The Library select shows "My fabrics" above "Library fabrics"; choosing one adds a copy to the project and puts it on the selected pieces (one undo step).
- [x] The user can rename and delete a fabric in My fabrics; a project that has a copy keeps it.
- [x] My fabrics stay after a reload and in another project; export and import of one fabric as a file is optional (say if left out).
- [x] Unit tests and a browser check (save, reload, add to a new project).
