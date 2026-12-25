# QEMU, Vagrant and the provider plugin in one image, so that the VM host needs only docker and /dev/kvm: no root, no
# packages. Built by scripts/windows-vm.sh. Nothing of Microsoft is in it.
FROM debian:trixie-slim

RUN apt-get update \
 && apt-get install -y --no-install-recommends 7zip ca-certificates curl nftables openssh-client ovmf \
      procps python3 qemu-system-x86 qemu-utils swtpm wimtools xorriso \
 && rm -rf /var/lib/apt/lists/*

# https://releases.hashicorp.com/vagrant/2.4.9/vagrant_2.4.9_SHA256SUMS
RUN curl -fsSLo /tmp/vagrant.deb https://releases.hashicorp.com/vagrant/2.4.9/vagrant_2.4.9-1_amd64.deb \
 && echo "42d830d05e6e9e647f8a5c854d9f5295e319dac74edd37d54b97b4f29cbbd70d  /tmp/vagrant.deb" | sha256sum -c - \
 && dpkg -i /tmp/vagrant.deb && rm /tmp/vagrant.deb

# https://rubygems.org/gems/vagrant-qemu/versions/0.8.0 (MIT)
RUN mkdir -p /opt/gems \
 && curl -fsSLo /opt/gems/vagrant-qemu-0.8.0.gem https://rubygems.org/downloads/vagrant-qemu-0.8.0.gem \
 && echo "8cb49461bb9c5e68e12201044dfe902f5e1145b0042fe7bd9e0c384776d85b31  /opt/gems/vagrant-qemu-0.8.0.gem" \
    | sha256sum -c -

# Microsoft's OpenSSH server, put on the seed disc: Windows then needs no download to be reachable.
# https://github.com/PowerShell/Win32-OpenSSH/releases/tag/10.4.0.0p1-Preview
RUN mkdir -p /opt/seed \
 && curl -fsSLo /opt/seed/openssh.msi \
      https://github.com/PowerShell/Win32-OpenSSH/releases/download/10.4.0.0p1-Preview/OpenSSH-Win64-v10.4.0.0.msi \
 && echo "788d8643464a01eb63640a2fd746f9ed23d106b5a901a35f88dc8cd40e446ac9  /opt/seed/openssh.msi" | sha256sum -c -

# The same user id as on the host, so that the files of the VM belong to the host's user and nothing runs as root.
ARG HOST_UID=1000
RUN useradd --uid "$HOST_UID" --create-home vm && mkdir -p /opt/vagrant.d /state /vm && chown vm: /opt/vagrant.d /state
USER vm
ENV VAGRANT_HOME=/opt/vagrant.d VAGRANT_CWD=/vm VAGRANT_DOTFILE_PATH=/state/vagrant \
    VAGRANT_CHECKPOINT_DISABLE=1 VAGRANT_DEFAULT_PROVIDER=qemu
RUN vagrant plugin install /opt/gems/vagrant-qemu-0.8.0.gem

COPY . /vm/
CMD ["/vm/entry.sh"]
